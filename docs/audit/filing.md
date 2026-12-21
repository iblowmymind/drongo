# Filing 4/5: what the SDS 12 and 14 servers do

Read from the translated `p10.v5` and `p10.v4` of SDS 14 (Solaris) and SDS 12 (SunOS), function by function (`FS_*` and their helpers). SDS 12 and 14 agree on everything below unless a line says otherwise; `p10.v4` and `p10.v5` share the code. Access rights in the code are letters: `r` read, `w` write, `o` owner, `a` add, `d` remove. Drongo follows everything below, with tests in `src/xns/filing/tests.rs`, except what COVERAGE.md lists as left; COVERAGE.md "File Service" says what is left.

## Every procedure

- `check_session` first: an unknown session or wrong verifier is SessionError before anything else.
- Attributes a procedure may not be given (`check_for_forbidden_attributes`, one table per procedure, identical in SDS 12/14 and v4/v5) give AttributeTypeError(disallowed, the first such attribute in the sequence). Attributes not in the table and not used by the procedure are ignored.
  - Open: accessList, checksum, childrenUniquelyNamed, createdBy, createdOn, dataSize, defaultAccessList, isDirectory, isTemporary, modifiedBy, modifiedOn, numberOfChildren, ordering, position, readBy, readOn, storedSize, subtreeSize, subtreeSizeLimit, type.
  - Create, Store: fileID, modifiedBy, modifiedOn, numberOfChildren, parentID, pathname, readBy, readOn, storedSize, subtreeSize.
  - ChangeAttributes: fileID, isDirectory, isTemporary, modifiedBy, modifiedOn, numberOfChildren, parentID, pathname, readBy, readOn, storedSize, subtreeSize.
  - Copy, Move, Deserialize: checksum, childrenUniquelyNamed, createdBy, createdOn, dataSize, fileID, isDirectory, modifiedBy, modifiedOn, numberOfChildren, ordering, parentID, pathname, readBy, readOn, storedSize, subtreeSize, type.
  - Replace: accessList, childrenUniquelyNamed, defaultAccessList, fileID, isDirectory, isTemporary, modifiedBy, modifiedOn, name, numberOfChildren, ordering, parentID, pathname, position, readBy, readOn, storedSize, subtreeSize, subtreeSizeLimit, type, version.

## Logon

- Unknown volume, or a volume that is offline: ServiceError(serviceUnavailable = 2), not serviceUnknown, in v4 and v5.
- Strong credentials: expired credentials give AuthenticationError(credentialsExpired = 4); a verifier whose time is more than 36000 s (10 hours) before the server's clock gives AuthenticationError(verifierExpired = 2). A verifier from the future is accepted. The verifier returned is the client's timestamp + 1, sealed with the conversation key.
- Simple credentials are checked with the Authentication Service; the user's distinguished name comes from the Clearinghouse (failure: ServiceError(cannotAuthenticate = 0)).

## Close

- Closing a handle on a file whose isTemporary is TRUE deletes the file. SDS leaves it when the session ends without a Close (`free_context`); Drongo deletes it, as Services 11.2 does. Locks the handle held are released.

## Open

- A non-null directory handle with none of name, pathname, fileID: AttributeTypeError(missing = 5, fileID). A directory handle that is not a directory: HandleError(directoryRequired = 2). The null handle with none of them opens the root.
- parentID names the directory to look in: unknown is AccessError(fileNotFound = 5), not a directory HandleError(directoryRequired).
- fileID is looked up first, then name (with version) in the directory, then pathname relative to the directory (the root for the null handle). Not found: AccessError(fileNotFound).
- Controls: a lock that cannot be had is AccessError(fileInUse = 4).

## Create, Store

- Defaults merged under what the client gives: access list defaulted, checksum, childrenUniquelyNamed FALSE, createdOn/By now/caller, filed by and on (24, 25) caller/now, isTemporary FALSE, modifiedOn/By now/caller, ordering, readOn/By null, type, subtreeSizeLimit null. Checksum, storedSize and fileID are then dropped from what is stored, so checksum always reads 177777B.
- Needs add (`a`) on the directory. A non-directory: HandleError(directoryRequired).
- Store with a source other than immediate (null included): TransferError(aborted = 0), checked before the directory handle ("bulk data transfert not immediate").
- The drawer's subtreeSizeLimit against its subtreeSize (`CheckLimit`) before the data, then every directory above against its own (`PropagateSubtreeChanges`; also Create, Copy, Move, Replace, ReplaceBytes, Deserialize): SpaceError(allocationExceeded = 0); the disk full (`CheckPartition`): SpaceError(mediumFull = 2).
- A parent whose childrenUniquelyNamed is TRUE and already has the name: InsertionError(fileNotUnique = 1). No name (and, for Deserialize, no pathname): AttributeTypeError(missing, name).

## Delete

- Null handle: HandleError(nullDisallowed = 1). Needs write (`w`) on the file and remove (`d`) on its parent. A file another handle has open (or a directory with open files inside): AccessError(fileInUse = 4). Directories are deleted with everything in them.

## GetAttributes

- Null handle: HandleError(nullDisallowed). Allowed with read on the file or read on its parent. Defaulted access lists are expanded (the parent's list given).

## ChangeAttributes

- Null handle: HandleError(nullDisallowed). A name or version equal to the current one is dropped from the change. modifiedOn/By are set to now and the caller.
- Needs write on the file; name, version, subtreeSizeLimit and position need write on the parent too; accessList and defaultAccessList need owner on the file or write on the parent.
- Renaming a file that is open (or has open files inside): AccessError(fileInUse). childrenUniquelyNamed set TRUE on a directory with duplicate names, or a rename that makes a duplicate where names must be unique: AttributeTypeError(unreasonable = 2, childrenUniquelyNamed).

## UnifyAccessLists

- Null handle: HandleError(nullDisallowed); not a directory: HandleError(directoryRequired). Needs write. Every descendant's access list becomes defaulted.

## Copy, Move

- Copy: modifiedOn/By now, readOn/By null, isTemporary FALSE; version and position are not copied. Needs add on the destination and read on the whole source subtree. Copying a directory into itself or below: InsertionError(loopInHierarchy = 2).
- Move: null handle HandleError(nullDisallowed); a file in use AccessError(fileInUse); needs add on the destination (else AccessError(accessRightsInsufficient = 0)), read and write on the file, remove on its old parent. A name already there where names are unique: InsertionError(fileNotUnique = 1). Into itself: InsertionError(loopInHierarchy).

## Retrieve, RetrieveBytes

- A sink other than immediate (null included): TransferError(aborted = 0). Needs read on the file. readOn/By are set.
- A file whose stored type attribute is 2 (text) (`IsXnsAsciiFile`) goes out with each LF turned into CR, in Retrieve, RetrieveBytes and Serialize. `convert_buffer_to_lf` exists but nothing calls it: Store keeps the bytes as given.
- RetrieveBytes: a range past the end, or on a symbolic link: RangeError(unreasonable = 2); the size unreadable: AccessError(fileDamaged = 3).

## Replace, ReplaceBytes

- A source other than immediate: TransferError(aborted). Null handle: HandleError(nullDisallowed). Needs write.
- Replace sets createdOn/By and modifiedOn/By to now and the caller (the content is new); ReplaceBytes sets them too and resets the checksum. The data goes to a temporary file first: an aborted transfer leaves the old content and is TransferError(aborted).
- A drawer over its limit after the replace: SpaceError(allocationExceeded).

## Sessions

- `check_session` looks the session up by token (unknown: SessionError(tokenInvalid)) and never fails on the verifier: for strong credentials it keeps a newer one. The server process of a connection exits when its 3000 s alarm fires without a call (`set_continuance_timer`), and its sessions go with it. Continue answers 600 s.

## Access rights

- `CheckAccessRights`: an administrator of the domain has every right. Otherwise `CheckXNSAccessRights`: the file's own access list if it has one (not defaulted), else what it inherits from its directory, up the tree to the volume root. A list is checked names first (`UserMatches`, `*` patterns), then groups through the Clearinghouse (`IsMemberOfGroup`).
- `GetControls` answers the access control with the caller's rights (`CheckEffectiveAccess` for each of r, w, o, a, d).
- `List`: read on the directory; a subdirectory the caller may not read is passed over ("no read access to subdirectory %s, Continuing"). `Find`: read on the directory, nothing found AccessError(fileNotFound).

## Filing 4

- Access entries carry their rights as one word, a set: read 0x10, write 0x08, owner 0x04, add 0x02, remove 0x01, 0xffff all (`convert_access_entry_4to5`, `_5to4`).
- storedSize (26), subtreeSize (27) and subtreeSizeLimit (28) are in 512-byte pages, rounded up going to Filing 4; all ones stays (`convert_attribute_size_4to5`, `_5to4`).

## Deserialize, attribute by attribute (read 2026-12-20)

`deserialize_main_file` (the top file) and `deserialize_file` (each file inside) build one
sequence with `MergeAttributeSequences(dst, src)`, in which an attribute of `src` replaces
`dst`'s of the same type: defaults first (defaulted access list, checksum 177777B, modifiedBy and
modifiedOn the caller and now, readBy null and readOn 0, subtreeSizeLimit null; inside the tree
also filedBy and filedOn the caller and now, `get_filed_attributes`), then the serialized
attributes (version 2's through `convert_attributes_4to5`), then for the top file the call's
attributes, for a file inside its position (its index + 1) under everything else. dataSize is
removed; type and name are read for the data file; the rest goes through
`interprete_file_attributes_for_store` (Create's defaults and checks, which drop checksum,
storedSize and fileID) and `ChangeMultiAttributes`. A directory's children follow its content
(`.XNSDirContent`); a data file with children logs it and makes none of them.

Drongo did all of this except filed by and on, which no file Drongo made had: now every created
file gets them unless given (test
`files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept`). Done 2026-12-20 as well: a file inside the tree
takes its index + 1 as its position beneath its other attributes, and a data file's children are
read through and none is made (test
`files_inside_a_deserialized_tree_take_their_places_and_a_data_file_makes_no_children`).
