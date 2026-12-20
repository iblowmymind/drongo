import ghidra.app.script.GhidraScript;
import ghidra.app.decompiler.*;
import ghidra.app.cmd.function.CreateFunctionCmd;
import ghidra.program.model.listing.*;
import ghidra.program.model.mem.*;
import ghidra.program.model.address.*;
import ghidra.program.model.pcode.JumpTable;
import java.io.*;
import java.util.*;
import java.util.regex.*;

/* Decompile every function (or those matching args[1]) to args[0], with data pointers to
   functions in args[0].ptrs.  GVX code switches through hashed tables of (value, label)
   pairs that the decompiler cannot follow: each such table is read and given to the
   decompiler as a jump-table override, then the function is decompiled again. */
public class DecompAll extends GhidraScript {
    Pattern warn = Pattern.compile("Could not recover jumptable at 0x([0-9a-f]+)");
    Pattern table = Pattern.compile("\\(&DAT_([0-9a-f]{8}) \\+ (\\w+)\\)");
    Pattern mask = Pattern.compile("\\+ 8 & (0x[0-9a-f]+)");

    String decompile(DecompInterface d, Function f) {
        DecompileResults r = d.decompileFunction(f, 180, monitor);
        if (r == null || !r.decompileCompleted()) return null;
        return r.getDecompiledFunction().getC();
    }

    @Override
    public void run() throws Exception {
        String out = getScriptArgs()[0];
        Pattern only = getScriptArgs().length > 1 ? Pattern.compile(getScriptArgs()[1]) : null;
        Memory mem = currentProgram.getMemory();
        if (only == null) {
            PrintWriter p = new PrintWriter(new FileWriter(out + ".ptrs"));
            for (MemoryBlock b : mem.getBlocks()) {
                p.println("BLOCK " + b.getName() + " " + b.getStart() + " " + b.getSize());
                if (!b.isInitialized() || b.isExecute()) continue;
                Address a = b.getStart();
                for (long o = 0; o + 4 <= b.getSize(); o += 4) {
                    Address x = a.add(o);
                    long v = mem.getInt(x) & 0xffffffffL;
                    Address t;
                    try { t = a.getNewAddress(v); } catch (Exception e) { continue; }
                    Function f = getFunctionAt(t);
                    if (f != null) p.println("PTR " + x + " " + f.getName());
                }
            }
            p.close();
        }
        DecompInterface d = new DecompInterface();
        d.openProgram(currentProgram);
        PrintWriter w = new PrintWriter(new FileWriter(out));
        for (Function f : currentProgram.getFunctionManager().getFunctions(true)) {
            if (f.isExternal() || f.isThunk()) continue;
            if (only != null && !only.matcher(f.getName()).matches()) continue;
            String c = decompile(d, f);
            Set<String> done = new HashSet<>();
            for (int round = 0; c != null && round < 8; round++) {
                Matcher m = warn.matcher(c);
                if (!m.find()) break;
                String jmp = m.group(1);
                if (!done.add(jmp)) break;
                Matcher t = table.matcher(c), k = mask.matcher(c);
                if (!t.find() || !k.find()) break;
                Address tab = toAddr(Long.parseLong(t.group(1), 16));
                int n = Integer.decode(k.group(1)) / 8 + 1;
                ArrayList<Address> dest = new ArrayList<>();
                for (int i = 0; i < n; i++) {
                    Address lab = toAddr(mem.getInt(tab.add(8L * i + 4)) & 0xffffffffL);
                    if (!dest.contains(lab)) dest.add(lab);
                }
                try {
                    JumpTable jt = new JumpTable(toAddr(Long.parseLong(jmp, 16)), dest, true);
                    jt.writeOverride(f);
                    CreateFunctionCmd.fixupFunctionBody(currentProgram, f, monitor);
                } catch (Exception e) { break; }
                d.closeProgram(); d.openProgram(currentProgram);
                c = decompile(d, f);
            }
            w.println("// ==== " + f.getName() + " @ " + f.getEntryPoint());
            if (c != null) w.println(c.replaceAll("(?m)^/\\* WARNING: Removing unreachable block.*\\n", ""));
            else w.println("// decompile failed");
        }
        w.close();
    }
}
