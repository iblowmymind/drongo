# SDS 12 and SDS 14 programs

Every behaviour function of the SDS programs (the generated Courier marshalling, allocators and debug printers left out), with whether SDS 12 (GVX 1.0, SunOS a.out, read through `tools/aout2elf.py`) and SDS 14 (GVX 2.1, Solaris ELF) have it, the Drongo code that answers for it, and its status. Written by `tools/coverage-inventory.py`; statuses from `docs/coverage/status.tsv`.

## fileservice-p10.v5: Filing 5 server (1051/1092)

Drongo: src/xns/filing

| Function | SDS 12 | SDS 14 | Status |
|---|---|---|---|
| AccelFileName | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| AccessListToAttr | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AccessListToAttr4 | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AccessListToAttr5 | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AcquireExclusiveImplicitLock | yes | yes | checked (implicit locks per call, fileInUse (Service::implicit; tests another_sessions_exclusive_lock_stops_reading_and_its_share_lock_stops_changing, serialize_checks_read_on_the_tree_before_its_sink_takes_a_null_one_and_stops_at_a_locked_file)) |
| AcquireSharedImplicitLock | yes | yes | checked (implicit locks per call, fileInUse (Service::implicit; tests another_sessions_exclusive_lock_stops_reading_and_its_share_lock_stops_changing, serialize_checks_read_on_the_tree_before_its_sink_takes_a_null_one_and_stops_at_a_locked_file)) |
| add_attr_seq_in_sequence | yes | yes | n/a (attribute sequence and status helpers) |
| Add_DBS_SecondaryProperty | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| add_hblklist | yes |  | n/a (memory allocator and garbage collector) |
| Add_SecondaryProperty |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| AddAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| AddAllExtAttributes | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| AddAttrInSequence | yes | yes | n/a (attribute sequence and status helpers) |
| addAttrSeqInPreallocSequence | yes | yes | n/a (attribute sequence and status helpers) |
| AddAttrToAttrRecord | yes | yes | n/a (attribute sequence and status helpers) |
| AddEntryChangeAttr | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddEntryCopy | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddEntryCreate | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddEntryDelete | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddEntryDeserialize | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddEntryInAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| AddEntryInTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| AddEntryInternal | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddEntryMove | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddEntryRename | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddEntryStore | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddFileInAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| AddGroupPropertyID | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| AddMember | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| AddRandomDiscrAttribute | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| affiche | yes |  | n/a (debug and console printing) |
| AllFilesUnique | yes | yes | checked (childrenUniquelyNamed, names compared without case (tests a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused, a_rename_keeping_the_name_keeps_the_version_and_a_unique_folder_does_not_count_the_file_itself)) |
| alloc_context | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| alloc_file_handle | yes | yes | checked (handles: invalid HandleError [invalid], null where disallowed [nullDisallowed] (Service::handle)) |
| alloc_file_handle0 | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| alloc_internal_file_handle | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| allocaobj | yes |  | n/a (memory allocator and garbage collector) |
| Allocate | yes | yes | n/a (memory allocator and garbage collector) |
| Allocate_Sequence_of_Unspecified | yes | yes | n/a (memory allocator and garbage collector) |
| AllocateFilterNode | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| AllocateSTNode | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| allochblk | yes |  | n/a (memory allocator and garbage collector) |
| allocobj | yes |  | n/a (memory allocator and garbage collector) |
| AreSimpleCredentialsValid | yes | yes | read (simple credentials checked with the Authentication Service, distinguished name from the Clearinghouse; Drongo checks in-process (ProcessSimpleAuth)) |
| ASCIItoInteger | yes | yes | n/a (C library and string helpers) |
| AssignNewPositionsForDir | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| AssignNewPositionsForTable | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| ATH_BUILD_KEY |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| ATH_DECRYPT_CBCC |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| ATH_ENCRYPT_CBCC |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| ATH_ENCRYPT_ECB |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| ATH_SET_ODD_PARITY |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| atoib |  | yes | n/a (C library and string helpers) |
| AttrDirAccess | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| AttrDirName | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| AttrFileAccess | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| AttrFileName | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| attribute_file_p | yes | yes | n/a (SDS attribute files; Drongo keeps attributes in .xns-attributes, hidden as clutter) |
| attribute_here | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| AttributeFileDate | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| AttrInAccelFile | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| AttrToAccessList | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToAccessList4 | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToAccessList5 | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToBoolean | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToCardinal | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToCHNameString | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToFileID | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToLongCardinal | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToOrdering | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToPosition | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToString | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToUser | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrTypeInSequence | yes | yes | n/a (attribute sequence and status helpers) |
| Auth_CredCheck | yes |  | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| Authentication2_ChangeSimpleKey | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| Authentication2_ChangeStrongKey | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| Authentication2_CheckSimpleCredentials | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| Authentication2_CreateSimpleKey | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| Authentication2_CreateStrongKey | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| Authentication2_DeleteSimpleKey | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| Authentication2_DeleteStrongKey | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| Authentication2_GetStrongCredentials | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| BackoutChanges | yes | yes | checked (a failed Store or Deserialize leaves nothing (test a_store_larger_than_memory_bulk_data_goes_to_disk_whole_and_an_abandoned_one_leaves_nothing)) |
| bd_check | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| bdt_error | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| bdt_sink_chservers | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| bdt_sink_servers | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| bdt_source_group_propid | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| bdt_termination_procedure | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| BooleanToAttr | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| BroadcastForServers | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| BuildAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| BuildFilterTree | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| BuildSTTree | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| BusErrorSignalHandler | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| Bytes_Copy |  | yes | n/a (C library and string helpers) |
| Cache_Get_Members | yes |  | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Cache_Online_CHS_Addresses | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Cache_Search_Member | yes |  | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Cache_Sink_CHSMembers | yes |  | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Cache_Sink_Doms | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Cache_Sink_Members | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Cache_Sink_Objects | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Cache_Sink_Orgs | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Cache_Sink_Servers | yes |  | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Cache_Sink_Services | yes |  | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Caching_CHSMembers | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Caching_Domains | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Caching_Members | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Caching_Objects | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Caching_Organizations | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Caching_Servers | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Caching_Services | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| cancel_continuance_timer | yes | yes | checked (3000 s idle ends the server process and its sessions; Continue 600 s) |
| CardinalToAttr | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| cbcc_decrypt | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| cbcc_encrypt | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| CH_ExpandName | yes |  | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| ch_name_from_strings | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| CH_NameToString | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| CH_StringToName | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| ChangeAttribute | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ChangeAttributesInAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| ChangeAttrInSequence | yes | yes | n/a (attribute sequence and status helpers) |
| ChangeEntry | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| ChangeExtAttribute | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ChangeLock | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| ChangeMultiAttributes | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ChangeMultiExtAttributes | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ChangeOrderingFieldInAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| ChangeValue | yes | yes | n/a (not called or log plumbing) |
| CHCS_AddSecondProperty |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| check_against_null_handle | yes | yes | checked (null directory HandleError [nullDisallowed] in Create, Copy, Replace, UnifyAccessLists) |
| check_child_process_global_data | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| check_configuration_file | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| check_configuration_file_time | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| check_destination | yes | yes | checked (Copy/Move into itself or below: InsertionError [loopInHierarchy]) |
| check_destination_old | yes | yes | n/a (not called) |
| check_for_forbidden_attributes | yes | yes | checked (per-procedure tables (filing::forbidden)) |
| check_locks | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| check_not_failure | yes | yes | n/a (attribute sequence and status helpers) |
| check_serialize_version | yes | yes | checked (Deserialize (docs/audit/filing.md; tests a_serialized_folder_deserializes_into_the_same_tree, files_inside_a_deserialized_tree_take_their_places_and_a_data_file_makes_no_children)) |
| check_session | yes | yes | checked (token only, verifier not checked; 3000 s idle (set_continuance_timer)) |
| CheckAccelTableAttrs | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| CheckAccessControl | yes | yes | checked (a handle's access control limits its rights (Service::effective; test a_handle_opened_for_reading_only_may_not_write_and_gets_its_controls_back_one_by_one)) |
| CheckAccessList | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| CheckAccessListAliases | yes | yes | n/a (not called (aliases resolved by IsMemberOfGroup)) |
| CheckAccessListGroups | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| CheckAccessListNames | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| CheckAccessRights | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| CheckAccessRightsToSubtree | yes | yes | checked (read on a whole subtree for Copy and Serialize (Service::require_subtree)) |
| checkAllChildrenPids | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| CheckAttribute | yes | yes | checked (no value: AttributeValueError [disallowed, type]) |
| CheckChildrenPids | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| CheckEffectiveAccess | yes | yes | checked (a handle's access control limits its rights (Service::effective; test a_handle_opened_for_reading_only_may_not_write_and_gets_its_controls_back_one_by_one)) |
| CheckEntryPosition | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| CheckFIDtableEntry | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| CheckFileSizeConsistency | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| CheckFsSharedMemID | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| CheckGracePeriod | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| CheckLimit | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| CheckMainServersPids | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| CheckMembershipCache | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| CheckOrderingAttr | yes | yes | read (Serialize normalises ordering and user-name attributes before writing (GetSerAttributes); not traced to values) |
| CheckOrderingAttrInSeq | yes | yes | read (Serialize normalises ordering and user-name attributes before writing (GetSerAttributes); not traced to values) |
| CheckoutLicense | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| CheckPartition |  | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| CheckPids | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| CheckPointAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| CheckPositionsInDir | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| CheckSimpleCredsWithAuthServer | yes | yes | read (simple credentials checked with the Authentication Service, distinguished name from the Clearinghouse; Drongo checks in-process (ProcessSimpleAuth)) |
| CheckUnixAccessRights | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| CheckUserNameAttr | yes | yes | read (Serialize normalises ordering and user-name attributes before writing (GetSerAttributes); not traced to values) |
| CheckUserNameAttrInSeq | yes | yes | read (Serialize normalises ordering and user-name attributes before writing (GetSerAttributes); not traced to values) |
| CheckXNSAccessRights | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| ChekAccelFileAttrSeq | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| ChekKeyParityBits | yes | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| childProcessTermination | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| CHServers_To_Address | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| CleanChildPid | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| CleanInternalHandles | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| CleanMainServerPid | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| CleanPid | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| Clear_Bytes |  | yes | n/a (C library and string helpers) |
| ClearAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| ClearDirTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| ClearFilterNode | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| Clearinghouse3_AddGroupProperty | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_AddItemProperty | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_AddMember | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_AddSelf | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ChangeItem | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_CreateAlias | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_CreateObject | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_DeleteAlias | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_DeleteMember | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_DeleteObject | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_DeleteProperty | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_DeleteSelf | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_IsMember | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListAliases | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListAliasesOf | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListDomain | yes |  | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListDomains |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListDomainServed | yes |  | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListDomainsServed |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListObjects | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListOrganizations | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListProperties | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_LookupObject | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_RetrieveAddresses | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_RetrieveItem | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_RetrieveMembers | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| ClearinghouseNameDefault | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| CloseAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| CloseFIDtable | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| cmpFID | yes | yes | n/a (C library and string helpers) |
| CmpnUnspecified | yes | yes | n/a (C library and string helpers) |
| Compare_Lower_String | yes | yes | n/a (C library and string helpers) |
| Compare_NSAddresses | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Compare_Server_With_Service | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Compare_Upper_String | yes | yes | n/a (C library and string helpers) |
| CompareMemberShip | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| ComparePosition | yes | yes | read (children kept in name, date or position order; Drongo orders each listing by the directory's ordering (test a_scope_ordering_orders_each_directory_and_a_descending_one_walks_it_backward)) |
| ComparePositionAttributes | yes | yes | read (children kept in name, date or position order; Drongo orders each listing by the directory's ordering (test a_scope_ordering_orders_each_directory_and_a_descending_one_walks_it_backward)) |
| comparfn | yes | yes | n/a (C library and string helpers) |
| complete_handle_from_pathname | yes | yes | checked (Open by fileID, name and version, pathname (Service::identify, parse_pathname; test open_in_a_directory_needs_a_name_pathname_or_file_id_and_passes_over_other_attributes, a_file_id_opens_its_file_whatever_parent_id_comes_with_it)) |
| CompleteAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| CompNameInAttrSequences | yes | yes | n/a (attribute sequence and status helpers) |
| CompStringAttributesCaseI | yes | yes | n/a (attribute sequence and status helpers) |
| compute_checksum | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ComputePosition | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| ConnectToNextCHS | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| ConnectToNextCHServers | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| console_message | yes | yes | n/a (debug and console printing) |
| continuance_expiration | yes | yes | checked (3000 s idle ends the server process and its sessions; Continue 600 s) |
| convert_access_entry_4to5 | yes | yes | checked (Filing 4 access set word) |
| convert_access_entry_5to4 | yes | yes | checked (Filing 4 access set word) |
| Convert_ASCII_TO_XCC |  | yes | n/a (password hashing helper) |
| convert_attribute_access_4to5 | yes | yes | checked (Filing 4 access sets and page sizes (test a_filing_4_client_gets_access_sets_and_sizes_in_pages)) |
| convert_attribute_access_5to4 | yes | yes | checked (Filing 4 access sets and page sizes (test a_filing_4_client_gets_access_sets_and_sizes_in_pages)) |
| convert_attribute_size_4to5 | yes | yes | checked (pages) |
| convert_attribute_size_5to4 | yes | yes | checked (pages, rounded up) |
| convert_attributes_4to5 | yes | yes | checked (Filing 4 access sets and page sizes (test a_filing_4_client_gets_access_sets_and_sizes_in_pages)) |
| convert_attributes_5to4 | yes | yes | checked (Filing 4 access sets and page sizes (test a_filing_4_client_gets_access_sets_and_sizes_in_pages)) |
| convert_buffer_to_cr | yes | yes | checked (text LF to CR on the way out; host file type from its first bytes (tests a_host_text_file_is_retrieved_with_line_feeds_as_carriage_returns_and_a_stored_one_as_stored, a_host_file_is_typed_by_its_first_bytes_and_made_by_nobody_in_particular)) |
| convert_buffer_to_lf | yes | yes | n/a (not called) |
| Convert_String_Pas_To_Blocks |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| copy_block | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| copy_data_file | yes | yes | checked (Copy (tests folders_move_and_copy_keep_their_contents_and_a_moved_file_keeps_its_id, replace_renews_created_and_a_copy_keeps_created_but_takes_the_next_version)) |
| copy_directory | yes | yes | checked (Copy (tests folders_move_and_copy_keep_their_contents_and_a_moved_file_keeps_its_id, replace_renews_created_and_a_copy_keeps_created_but_takes_the_next_version)) |
| copy_file | yes | yes | checked (Copy (tests folders_move_and_copy_keep_their_contents_and_a_moved_file_keeps_its_id, replace_renews_created_and_a_copy_keeps_created_but_takes_the_next_version)) |
| copy_string | yes | yes | n/a (C library and string helpers) |
| CopyAttribute | yes | yes | n/a (attribute sequence and status helpers) |
| CopyKnownAccessTypes | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| correct_key_parity | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| cour_addr_req | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_bdt_finish | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_bdt_fork | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_begin_passthru | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_begin_passthru_when_idle | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_client_request | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_close_conn | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_close_other_conns |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_del_value | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_end_passthru | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_enter_service | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_establish_conn | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_establish_service | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_get_ret | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_get_value | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_handoff_fork | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_open_fd | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_poll_service | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_quit_service | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_raise | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_raise_system_error |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_register_helper | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_rem_addr_req |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_reset_uid | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Cour_Retrieve_Item | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_retrieve_item | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_send_call | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_send_call_get_ret | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_send_noproc_return | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_send_return | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_server_countdown | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_set_value | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_special_handoff_fork |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_timer | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| CpynUnspecified | yes | yes | n/a (C library and string helpers) |
| CrashSignalHandler | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| Create_Strong_Key_From_Pas |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| Create_Strong_Service_Pas |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| CreateEmptyAttrFile | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| CreateUserGroup | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Deallocate | yes | yes | n/a (memory allocator and garbage collector) |
| DebugAttributeSequence | yes | yes | n/a (debug and console printing) |
| decrement_bdt_count | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| decrypt_block | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| DegradeLock | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| del_hblklist | yes |  | n/a (memory allocator and garbage collector) |
| delete_attribute_file | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| delete_data_file | yes | yes | checked (Delete: what the caller may write goes, the rest stays (test deleting_a_folder_removes_what_the_caller_may_write_and_keeps_the_rest_with_the_folder)) |
| delete_directory | yes | yes | checked (Delete: what the caller may write goes, the rest stays (test deleting_a_folder_removes_what_the_caller_may_write_and_keeps_the_rest_with_the_folder)) |
| delete_file | yes | yes | checked (Delete: what the caller may write goes, the rest stays (test deleting_a_folder_removes_what_the_caller_may_write_and_keeps_the_rest_with_the_folder)) |
| delete_file0 | yes | yes | checked (Delete: what the caller may write goes, the rest stays (test deleting_a_folder_removes_what_the_caller_may_write_and_keeps_the_rest_with_the_folder)) |
| delete_file1 | yes | yes | checked (Delete: what the caller may write goes, the rest stays (test deleting_a_folder_removes_what_the_caller_may_write_and_keeps_the_rest_with_the_folder)) |
| DeleteEntry | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| DeleteEntryInAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| DeleteEntryInternal | yes | yes | checked (Delete: what the caller may write goes, the rest stays (test deleting_a_folder_removes_what_the_caller_may_write_and_keeps_the_rest_with_the_folder)) |
| DeleteFileID | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| DeleteFileIDFromPath | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| DeleteFileInAccFile | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| DeleteMember | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| DeletePartiallyCreatedFiles | yes | yes | checked (a failed Store or Deserialize leaves nothing (test a_store_larger_than_memory_bulk_data_goes_to_disk_whole_and_an_abandoned_one_leaves_nothing)) |
| DeleteSingleEntry | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| DeleteSubTree | yes | yes | checked (Delete: what the caller may write goes, the rest stays (test deleting_a_folder_removes_what_the_caller_may_write_and_keeps_the_rest_with_the_folder)) |
| DeleteTree | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| deserialize_contents | yes | yes | checked (Deserialize (docs/audit/filing.md; tests a_serialized_folder_deserializes_into_the_same_tree, files_inside_a_deserialized_tree_take_their_places_and_a_data_file_makes_no_children)) |
| deserialize_data_file | yes | yes | checked (Deserialize (docs/audit/filing.md; tests a_serialized_folder_deserializes_into_the_same_tree, files_inside_a_deserialized_tree_take_their_places_and_a_data_file_makes_no_children)) |
| deserialize_directory | yes | yes | checked (directory content kept, children made) |
| deserialize_file | yes | yes | checked (Deserialize (docs/audit/filing.md; tests a_serialized_folder_deserializes_into_the_same_tree, files_inside_a_deserialized_tree_take_their_places_and_a_data_file_makes_no_children)) |
| deserialize_main_file | yes | yes | checked (Deserialize (docs/audit/filing.md; tests a_serialized_folder_deserializes_into_the_same_tree, files_inside_a_deserialized_tree_take_their_places_and_a_data_file_makes_no_children)) |
| DetachChildServer | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| DisplayAccessEntry | yes | yes | n/a (debug and console printing) |
| DisplayAccessList | yes | yes | n/a (debug and console printing) |
| DisplayAccessType | yes | yes | n/a (debug and console printing) |
| DisplayAttribute | yes | yes | n/a (debug and console printing) |
| DisplayAttributeFile | yes | yes | n/a (debug and console printing) |
| DisplayAttributeInFile | yes | yes | n/a (debug and console printing) |
| DisplayAttributeSequence | yes | yes | n/a (debug and console printing) |
| DomainNameFromString | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| DummyLinkerFooler | yes | yes | n/a (memory allocator and garbage collector) |
| DuplicateAttribute | yes | yes | n/a (attribute sequence and status helpers) |
| DuplicateAttrSequence | yes | yes | n/a (attribute sequence and status helpers) |
| DuplicatePosition | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| ecb_decrypt | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| ecb_decrypt_sequence | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| ecb_encrypt | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| ecb_encrypt_sequence | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| encrypt_block | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| EndRPCCheckPointAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| endxnsuent | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| enumerate_directory | yes | yes | checked (List: each file in a next segment, empty last; depth, direction, ordering; unreadable subdirectories passed over (tests a_deep_list_gives_each_folder_then_its_contents_walking_each_level_in_the_scopes_direction, a_list_of_depth_zero_gives_nothing_and_a_count_of_zero_sets_no_limit); count overrun at depth>1 not copied) |
| equal_fid | yes | yes | n/a (C library and string helpers) |
| equal_inode | yes | yes | n/a (C library and string helpers) |
| equal_verifier | yes | yes | checked (strong verifier kept per session, never refused after Logon (test a_session_is_known_by_its_token_whatever_verifier_comes_with_it)) |
| etext | yes |  | n/a (memory allocator and garbage collector) |
| EvalBoolAgainstBoolAttr | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| EvalBooleanOp | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| EvalCardAgainstCardAttr | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| EvalDateAgainstDateAttr | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| EvalLongCaAgainstLongCaAttr | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| EvalLongCardinalOp | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| EvalPosAgainstPosAttr | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| EvalStringAgainstCHNameAttr | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| EvalStringAgainstStringAttr | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| EvalStringOp | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| EvaluateFilter | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| EvaluateFilterLeafNode | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| evalue_date_filter | yes | yes | n/a (older filter code, not called (pass_filter has no caller)) |
| evalue_filter | yes | yes | n/a (older filter code, not called (pass_filter has no caller)) |
| evalue_name_filter | yes | yes | n/a (older filter code, not called (pass_filter has no caller)) |
| evalue_position_filter | yes | yes | n/a (older filter code, not called (pass_filter has no caller)) |
| evalue_type_filter | yes | yes | n/a (older filter code, not called (pass_filter has no caller)) |
| evalue_version_filter | yes | yes | n/a (older filter code, not called (pass_filter has no caller)) |
| EvalVersionAgainstVersionAttr | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| ExistInAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| Expand_DomainName | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| expand_hp | yes |  | n/a (memory allocator and garbage collector) |
| Expand_Name | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| ExpandDefaultedAccessListAttr | yes | yes | checked (defaulted lists shown expanded and marked (test a_file_access_list_decides_and_one_without_takes_its_directorys_default, unifying_access_lists_marks_each_file_that_had_its_own_as_modified)) |
| ExpandUnixPath | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ExtractAttributeFromSequence | yes | yes | n/a (attribute sequence and status helpers) |
| FetchExtAttribute | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| FileDate | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| FileDirName | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| FileIDToAttr | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| FileNameFromPathname | yes | yes | checked (Open by fileID, name and version, pathname (Service::identify, parse_pathname; test open_in_a_directory_needs_a_name_pathname_or_file_id_and_passes_over_other_attributes, a_file_id_opens_its_file_whatever_parent_id_comes_with_it)) |
| FileUnique | yes | yes | checked (childrenUniquelyNamed, names compared without case (tests a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused, a_rename_keeping_the_name_keeps_the_version_and_a_unique_folder_does_not_count_the_file_itself)) |
| FileUnique2 |  | yes | checked (childrenUniquelyNamed, names compared without case (tests a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused, a_rename_keeping_the_name_keeps_the_version_and_a_unique_folder_does_not_count_the_file_itself)) |
| Filing5_ChangeAttributes | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_ChangeAttributes_Server |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_ChangeAttributes_Stub |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_ChangeControls | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_ChangeControls_Server |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_ChangeControls_Stub |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Close | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Close_Server |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Close_Stub |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Continue | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Continue_Server |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Continue_Stub |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Copy | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Copy_Server |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Copy_Stub |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Create | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Create_Server |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Create_Stub |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Delete | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Delete_Server |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Delete_Stub |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Deserialize | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Deserialize_Server |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Deserialize_Stub |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Find | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Find_Server |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Find_Stub |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_GetAttributes | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_GetAttributes_Server |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_GetAttributes_Stub |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_GetControls | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_GetControls_Server |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_GetControls_Stub |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_List | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_List_Server |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_List_Stub |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Logoff | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Logoff_Server |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Logoff_Stub |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Logon | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Logon_Server |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Logon_Stub |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Move | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Move_Server |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Move_Stub |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Open | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Open_Server |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Open_Stub |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Replace | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Replace_Server |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Replace_Stub |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_ReplaceBytes | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_ReplaceBytes_Server |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_ReplaceBytes_Stub |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Retrieve | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Retrieve_Server |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Retrieve_Stub |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_RetrieveBytes | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_RetrieveBytes_Server |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_RetrieveBytes_Stub |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Serialize | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Serialize_Server |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Serialize_Stub |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Server |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Store | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Store_Server |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_Store_Stub |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_UnifyAccessLists | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_UnifyAccessLists_Server |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Filing5_UnifyAccessLists_Stub |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| FillupStrWithChsName | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| FilterAttrSequence | yes | yes | n/a (attribute sequence and status helpers) |
| FilterInAccelerator | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| FilterToFilterLeaveNode | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| find_address | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Find_CHS_CB_From_NSAddress | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Find_CHServer_CB_From_Name | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Find_Domain_CB | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| find_if_is_directory | yes | yes | checked (Open by fileID, name and version, pathname (Service::identify, parse_pathname; test open_in_a_directory_needs_a_name_pathname_or_file_id_and_passes_over_other_attributes, a_file_id_opens_its_file_whatever_parent_id_comes_with_it)) |
| Find_Organization_CB | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| find_recursive_enumeration | yes | yes | checked (Find: first file passing, looking inside folders that fail (test find_passes_over_a_folder_that_fails_the_filter_but_looks_inside_it)) |
| Find_Server_CB_From_Name | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Find_Server_CB_From_NSAddress | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Find_Service_CB_From_Name | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Find_Service_CB_From_NSAddress | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| FindAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| FindEntryInAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| FindVersionNumber |  | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| FlushAndClose | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| found_file | yes | yes | checked (Find: first file passing, looking inside folders that fail (test find_passes_over_a_folder_that_fails_the_filter_but_looks_inside_it)) |
| Free_CHServer_CB | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| free_context | yes | yes | read (frees the context's file locks (free_file_locks)) |
| Free_Domain_CB | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| free_file_locks | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| Free_Organization_CB | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Free_Server_CB | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Free_Service_CB | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| FreeExtAttributes | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| FreeFilterNode | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| FreeFilterTree | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| freehblk | yes |  | n/a (memory allocator and garbage collector) |
| from_external_handle | yes | yes | checked (handles: invalid HandleError [invalid], null where disallowed [nullDisallowed] (Service::handle)) |
| fs_alloc_stats | yes | yes | n/a (memory allocator and garbage collector) |
| fs_bdt_read_end | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| fs_bdt_read_fill_buffer | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| fs_bdt_read_init | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| fs_bdt_write_end | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| fs_bdt_write_flush_buffer | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| fs_bdt_write_init | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| FS_ChangeAttributes | yes | yes | checked (unchanged name/version dropped, rights, fileInUse, childrenUniquelyNamed) |
| FS_ChangeControls | yes | yes | checked (only the named controls change; promote/degrade fileInUse; invalid lock and access rebuild not copied) |
| FS_Close | yes | yes | checked (temporary file deleted) |
| FS_Continue | yes | yes | checked (600 s) |
| FS_Copy | yes | yes | checked (null file or destination nullDisallowed, directoryRequired, add, read on subtree, loop; controls checked first (SDS after the copy: not copied)) |
| fs_cour_bdt_read | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| fs_cour_bdt_write | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| FS_Create | yes | yes | checked (forbidden, null directory nullDisallowed, add, directoryRequired, attributes, then controls (bad one unmakes the file)) |
| FS_Delete | yes | yes | checked (write on file, remove on parent, fileInUse) |
| FS_Deserialize | yes | yes | checked (forbidden, null directory AccessError, add; defaults then serialized then call's attributes; directory content kept; tree checked whole before anything made) |
| FS_Find | yes | yes | checked (read on directory, then a directory, then scope; first file passing; controls ignored by SDS (not copied: Drongo applies them)) |
| FS_GetAttributes | yes | yes | checked (read on file or parent, defaulted lists expanded) |
| FS_GetControls | yes | yes | checked (access control = caller's rights) |
| FS_List | yes | yes | checked (read on directory, immediate only, unreadable subdirectories skipped) |
| FS_Logoff | yes | yes | checked (check_session, free_context (locks only); temporaries stay) |
| FS_Logon | yes | yes | checked (unknown volume serviceUnavailable; strong verifier 36000 s, ticks+1 returned (carry into time)) |
| FS_Move | yes | yes | checked (null file nullDisallowed, destination directoryRequired, fileInUse, add, read+write, remove on parent, loop) |
| FS_Open | yes | yes | checked (missing fileID, directoryRequired, fileID/name/pathname order, locks fileInUse) |
| FS_Replace | yes | yes | checked (forbidden, null source returns, not immediate TransferError, then null handle and write; directory content replaced) |
| FS_ReplaceBytes | yes | yes | checked (null and not-immediate source before the handle; write; Filing 4 end of file 0x1FFFFFFF) |
| FS_Retrieve | yes | yes | checked (null sink returns before read; immediate only; LF to CR for text; directory content) |
| FS_RetrieveBytes | yes | yes | checked (null sink before read; range unreasonable, fileDamaged; Filing 4 end of file 0x1FFFFFFF) |
| FS_Serialize | yes | yes | checked (subtree read first, null sink returns, each file share-locked, read marked) |
| fs_stat | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| FS_Store | yes | yes | checked (forbidden, null source null handle, immediate only, add; directory content kept; controls checked first (SDS after the file is stored: not copied)) |
| fs_strtok | yes | yes | n/a (C library and string helpers) |
| FS_UnifyAccessLists | yes | yes | checked (descendants defaulted) |
| garbage_collect_contexts | yes | yes | n/a (memory allocator and garbage collector) |
| GarbageCollectEntry | yes | yes | n/a (membership cache upkeep) |
| gc_free | yes |  | n/a (memory allocator and garbage collector) |
| gc_init | yes |  | n/a (memory allocator and garbage collector) |
| gc_malloc | yes |  | n/a (memory allocator and garbage collector) |
| gc_malloc_atomic | yes |  | n/a (memory allocator and garbage collector) |
| gc_printf | yes |  | n/a (memory allocator and garbage collector) |
| gc_realloc | yes |  | n/a (memory allocator and garbage collector) |
| gcollect | yes |  | n/a (memory allocator and garbage collector) |
| get_attribute_in_sequence_from_type | yes | yes | n/a (attribute sequence and status helpers) |
| get_auth_err_msg | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| get_auth_pblm_msg | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| get_bdt_segment | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| get_children_uniquely_named_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| Get_CHS_Members | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| get_created_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| get_current_sp | yes |  | n/a (memory allocator and garbage collector) |
| get_data_filename | yes | yes | checked (directory content in .XNSDirContent (Drongo .xns-content)) |
| get_default_access_list_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| get_default_checksum_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| get_default_is_temporaty_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| get_default_type_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| get_des_key_block | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| get_directory_name | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| get_distinguished_name | yes | yes | read (simple credentials checked with the Authentication Service, distinguished name from the Clearinghouse; Drongo checks in-process (ProcessSimpleAuth)) |
| get_file_handle | yes | yes | checked (handles: invalid HandleError [invalid], null where disallowed [nullDisallowed] (Service::handle)) |
| get_filed_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| get_handle_from_fid | yes | yes | checked (Open by fileID, name and version, pathname (Service::identify, parse_pathname; test open_in_a_directory_needs_a_name_pathname_or_file_id_and_passes_over_other_attributes, a_file_id_opens_its_file_whatever_parent_id_comes_with_it)) |
| get_is_directory | yes | yes | checked (numberOfChildren, isDirectory, parentID, ordering attributes (Service::attribute)) |
| get_max_filename_length | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| get_modification_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| get_name | yes | yes | checked (Open by fileID, name and version, pathname (Service::identify, parse_pathname; test open_in_a_directory_needs_a_name_pathname_or_file_id_and_passes_over_other_attributes, a_file_id_opens_its_file_whatever_parent_id_comes_with_it)) |
| get_null_handle | yes | yes | checked (handles: invalid HandleError [invalid], null where disallowed [nullDisallowed] (Service::handle)) |
| get_null_read_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| get_null_subtreesizelimit_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| get_ordering_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| get_position_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| get_read_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| get_service_root | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| get_strong_verifier | yes |  | checked (strong verifier kept per session, never refused after Logon (test a_session_is_known_by_its_token_whatever_verifier_comes_with_it)) |
| get_tty | yes | yes | n/a (debug and console printing) |
| get_unix_pathname | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| get_version | yes | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| Get_XNS_User | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| GetAccessType | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| GetAllAttributes | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetAllExtAttributes | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetAllUnixFileAttributes | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetAttrFileSize | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetAttribute | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetAttributesInAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| GetAttrInSequence | yes | yes | n/a (attribute sequence and status helpers) |
| GetAttrInSequence0 | yes | yes | n/a (attribute sequence and status helpers) |
| GetAttrInSequence1 | yes | yes | n/a (attribute sequence and status helpers) |
| GetCalsType | yes | yes | checked (text LF to CR on the way out; host file type from its first bytes (tests a_host_text_file_is_retrieved_with_line_feeds_as_carriage_returns_and_a_stored_one_as_stored, a_host_file_is_typed_by_its_first_bytes_and_made_by_nobody_in_particular)) |
| GetChildrenCount | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| GetContextAccessRights | yes | yes | checked (a handle's access control limits its rights (Service::effective; test a_handle_opened_for_reading_only_may_not_write_and_gets_its_controls_back_one_by_one)) |
| GetCurrentUser | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetDataFile | yes | yes | checked (directory content file) |
| GetDirectoryTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| GetEmptyAttributeSequence | yes | yes | n/a (attribute sequence and status helpers) |
| GetEntryPosition | yes | yes | read (children kept in name, date or position order; Drongo orders each listing by the directory's ordering (test a_scope_ordering_orders_each_directory_and_a_descending_one_walks_it_backward)) |
| GetExplicitAccessList | yes | yes | checked (defaulted lists shown expanded and marked (test a_file_access_list_decides_and_one_without_takes_its_directorys_default, unifying_access_lists_marks_each_file_that_had_its_own_as_modified)) |
| GetExtAttribute | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetFIDkeyFromUnixPath | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetFileDrawer | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| GetFileIDFromUnixPath | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetFileIDFromUnixPathInternal | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetFileRandomDiscr | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetFilterAttributes | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| GetFilterAttributeTypes | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| GetFirstPosition | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| GetFsSharedMemID | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| GetGlobalChildrenCount | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| GetHashKey |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| GetHighestVersion | yes | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| GetHighestVersionFromPath | yes | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| GetID | yes | yes | n/a (not called or log plumbing) |
| GetLastModifiedTime | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetLastPosition | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| GetLimitFromNode | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| GetLowestVersion | yes | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| GetLowestVersionFromPath | yes | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| GetMainServersCount | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| GetMidPosition | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| GetMultiAttributes | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetMultiExtAttributes | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetMultiUnixFileAttributes | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetNameVersion | yes | yes | checked (Open by fileID, name and version, pathname (Service::identify, parse_pathname; test open_in_a_directory_needs_a_name_pathname_or_file_id_and_passes_over_other_attributes, a_file_id_opens_its_file_whatever_parent_id_comes_with_it)) |
| GetNbOfSharedLocks | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| GetNbOfSubFilesUsed | yes | yes | checked (other sessions' handles on a file or under it: fileInUse (Service::in_use)) |
| GetNbOfUses | yes | yes | checked (other sessions' handles on a file or under it: fileInUse (Service::in_use)) |
| GetNetworkAddress | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| GetNumberOfChildren | yes | yes | checked (numberOfChildren, isDirectory, parentID, ordering attributes (Service::attribute)) |
| GetOperationLogSize | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| GetOrderingAttr | yes | yes | checked (numberOfChildren, isDirectory, parentID, ordering attributes (Service::attribute)) |
| GetOrderingType | yes | yes | checked (numberOfChildren, isDirectory, parentID, ordering attributes (Service::attribute)) |
| GetParent | yes | yes | checked (numberOfChildren, isDirectory, parentID, ordering attributes (Service::attribute)) |
| GetParentName | yes | yes | checked (numberOfChildren, isDirectory, parentID, ordering attributes (Service::attribute)) |
| GetPathFromNode | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| GetPidsCount | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| GetPositionInAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| GetSerAttributes | yes | yes | checked (kept/dropped attributes (serial::KEPT, DROPPED)) |
| GetSerInterpretedAttributes | yes | yes | checked (kept attributes by version (serial::KEPT, KEPT_V2)) |
| GetSizeFromNode | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| GetSizeLimit | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| GetStoredSize | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| GetSubtreeSizeFromAttr | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| GetSubtreeSizeFromFile | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| getunix_name | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| getunix_name_NoClose | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| getunix_name_real | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetUnixEquivalentUser | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetUnixErrMsg | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetUnixFile_type | yes | yes | checked (text LF to CR on the way out; host file type from its first bytes (tests a_host_text_file_is_retrieved_with_line_feeds_as_carriage_returns_and_a_stored_one_as_stored, a_host_file_is_typed_by_its_first_bytes_and_made_by_nobody_in_particular)) |
| GetUnixFileAttribute | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetUnixFileFromXnsName | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetUnixPathFromFileID | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetVersion | yes | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| getXNSuser | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| getxnsuser_ent | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| grab_context | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| Hash_Pas |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| hashpass | yes | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| hex_val | yes | yes | n/a (C library and string helpers) |
| HighestVersion | yes | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| holdsigs | yes |  | n/a (C library and string helpers) |
| iGetNbOfSharedLocks | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| iGetNbOfSubFilesUsed | yes | yes | checked (other sessions' handles on a file or under it: fileInUse (Service::in_use)) |
| iGetNbOfUses | yes | yes | checked (other sessions' handles on a file or under it: fileInUse (Service::in_use)) |
| iIsExclusivelyLocked | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| increment_bdt_count_and_fork | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Init_CHServers | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| init_context | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| init_context_area | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| Init_Domains | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| init_file_handle | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| init_hblklist | yes |  | n/a (memory allocator and garbage collector) |
| init_multi_calls | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Init_Organizations | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Init_Servers | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Init_Services | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| init_size_map | yes |  | n/a (memory allocator and garbage collector) |
| InitAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| InitAccess | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| InitContextLockFlags | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| InitializeScavLog | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| InitilizeOpLog | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| InitPidsArray | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| InsertEntryAfter | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| InsertEntryBefore | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| InsertEntryByDate | yes | yes | read (children kept in name, date or position order; Drongo orders each listing by the directory's ordering (test a_scope_ordering_orders_each_directory_and_a_descending_one_walks_it_backward)) |
| InsertEntryByName | yes | yes | read (children kept in name, date or position order; Drongo orders each listing by the directory's ordering (test a_scope_ordering_orders_each_directory_and_a_descending_one_walks_it_backward)) |
| InsertEntryByPosition | yes | yes | read (children kept in name, date or position order; Drongo orders each listing by the directory's ordering (test a_scope_ordering_orders_each_directory_and_a_descending_one_walks_it_backward)) |
| InsertEntryInTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| interprete_authentication_error | yes | yes | read (simple credentials checked with the Authentication Service, distinguished name from the Clearinghouse; Drongo checks in-process (ProcessSimpleAuth)) |
| interprete_authentication_problem | yes | yes | read (simple credentials checked with the Authentication Service, distinguished name from the Clearinghouse; Drongo checks in-process (ProcessSimpleAuth)) |
| interprete_controls | yes | yes | checked (defaults lock none, timeout 20, all access; invalid lock or access type ControlValueError [illegal, type]) |
| interprete_file_attributes_for_store | yes | yes | checked (unique names, missing name, limit) |
| interprete_scope | yes | yes | checked (defaults count 177777B, depth 1, forward, all; last of each type counts (test a_scope_takes_the_last_of_each_kind_a_zero_depth_and_an_ordering)) |
| invisible_file_p | yes | yes | checked (.XNSDirContent and attribute files are no children (tree::is_clutter)) |
| iRenameHandles | yes | yes | read (handles follow a moved or renamed file (Service::moved)) |
| is_correct_login | yes |  | n/a (not called or log plumbing) |
| is_current_context_locked | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| is_failure | yes | yes | n/a (attribute sequence and status helpers) |
| Is_Member | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| is_not_failure | yes | yes | n/a (attribute sequence and status helpers) |
| is_not_success | yes | yes | n/a (attribute sequence and status helpers) |
| is_service_root | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| is_success | yes | yes | n/a (attribute sequence and status helpers) |
| is_symbolic_link | yes | yes | read (RetrieveBytes on a symbolic link RangeError [unreasonable], Serialize sends null content; Drongo makes no links) |
| is_type | yes | yes | checked (text LF to CR on the way out; host file type from its first bytes (tests a_host_text_file_is_retrieved_with_line_feeds_as_carriage_returns_and_a_stored_one_as_stored, a_host_file_is_typed_by_its_first_bytes_and_made_by_nobody_in_particular)) |
| is_unix_directory | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| IsAccessTypeKnown | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| isalnum | yes |  | n/a (C library and string helpers) |
| isalpha | yes |  | n/a (C library and string helpers) |
| isascii | yes |  | n/a (C library and string helpers) |
| iscntrl | yes |  | n/a (C library and string helpers) |
| isdigit | yes |  | n/a (C library and string helpers) |
| IsExclusivelyLocked | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| IsExplicitName | yes | yes | checked (Open by fileID, name and version, pathname (Service::identify, parse_pathname; test open_in_a_directory_needs_a_name_pathname_or_file_id_and_passes_over_other_attributes, a_file_id_opens_its_file_whatever_parent_id_comes_with_it)) |
| isExtAttr | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| IsFsSharedMemIDValid | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| isgraph | yes |  | n/a (C library and string helpers) |
| islower | yes |  | n/a (C library and string helpers) |
| IsMasterKey | yes | yes | read (master-key backdoor: deliberate deviation, not copied) |
| IsMediumFull | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| IsMember | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| IsMember_NoAlias | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| IsMemberOfGroup | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| IsMembershipCacheEntry | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| IsNullCompInChName | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| IsNullCompInChNameStr | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| isprint | yes |  | n/a (C library and string helpers) |
| ispunct | yes |  | n/a (C library and string helpers) |
| isspace | yes |  | n/a (C library and string helpers) |
| isupper | yes |  | n/a (C library and string helpers) |
| IsUserAttrType | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| IsVolumeOnline | yes | yes | read (an offline volume: Logon ServiceError [serviceUnavailable] (FS_Logon)) |
| isxdigit | yes |  | n/a (C library and string helpers) |
| IsXnsAsciiFile | yes | yes | checked (text LF to CR on the way out; host file type from its first bytes (tests a_host_text_file_is_retrieved_with_line_feeds_as_carriage_returns_and_a_stored_one_as_stored, a_host_file_is_typed_by_its_first_bytes_and_made_by_nobody_in_particular)) |
| ItemToString | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| l_allfeat | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_any_set | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_asc_date | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_basic_conn | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_bin_date | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_br | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_check | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_checkoff | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_cksum_ok | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_clr_rcv_queue |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_conn_msg | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_connect | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_connect_port |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_crypt | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_date | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_extract_date | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_featon | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_get_cksum | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_get_date | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_get_id | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_get_k_ver | yes |  | n/a (FLEXlm software licensing (out of scope)) |
| l_get_lfile |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_get_port |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_getattr | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_getattr_init | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_getexp | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_getid_type | yes |  | n/a (FLEXlm software licensing (out of scope)) |
| l_handshake | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_hbs | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_host | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_init_file | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_int_month | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_k_check | yes |  | n/a (FLEXlm software licensing (out of scope)) |
| l_kern_peek | yes |  | n/a (FLEXlm software licensing (out of scope)) |
| l_key | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_lfclose |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_lfgets |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_lfseek |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_master_list | yes |  | n/a (FLEXlm software licensing (out of scope)) |
| l_master_list_lfp |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_modify | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_movelong | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_msg_cksum | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_msgrdy | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_open_file | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_parse_feature_line | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_parse_server_line | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_rcvheart | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_rcvmsg | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_rcvmsg_type |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_read_lfile |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_select_one | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_sndmsg | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_start_ok | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_str_crypt | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_str_dcrypt | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_string_key | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_upgrade_feat | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_zinit | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lis_getunitid |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_auth_data | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_check | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_checkout | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_disconn | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_display | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_errstring | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_flush_config | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_get_config | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_gethostid | yes |  | n/a (FLEXlm software licensing (out of scope)) |
| lm_getid_type |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_hostname | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_idle | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_init | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_lic_where | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_master_list |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_next_conf | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_perror | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_set_attr | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_setup | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_status | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_test_conf | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_timer | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_username | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| load_configuration_file | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| local_address | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| local_address_with_net | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| lock_allocation_table | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| lock_context | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| lock_context_and_allocation | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| lock_father | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| lock_file_locks | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| LockFile | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| LongCardinalToAttr | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| Lookup_CHServers_Address | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Lookup_WellKnown_CHServers | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| LookupDistinguishedName | yes | yes | read (simple credentials checked with the Authentication Service, distinguished name from the Clearinghouse; Drongo checks in-process (ProcessSimpleAuth)) |
| LookupServiceRoot | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| lowercase | yes | yes | n/a (C library and string helpers) |
| lowercasen | yes | yes | n/a (C library and string helpers) |
| LowestVersion | yes | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| lu_getdtablesize |  | yes | n/a (C library and string helpers) |
| lu_gethostid |  | yes | n/a (C library and string helpers) |
| main | yes | yes | **open** |
| make_control_sequence | yes | yes | checked (a handle's access control limits its rights (Service::effective; test a_handle_opened_for_reading_only_may_not_write_and_gets_its_controls_back_one_by_one)) |
| MakeAttributesWithTypes | yes | yes | n/a (attribute sequence and status helpers) |
| MakeAuth1SimCredsVer | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| MakeDataFileName | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| MakeDirectoryName | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| MakeEntryFromAttributes | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| MakeEntryFromFile | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| MakeFileName | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| MakeLocalAddressString | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| MakeOplogPath | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| MakeScavLogPath | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| MakeSimCredsAndVer | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| MakeSimCredsVer | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| MakeSimpleCredsAndVerifier | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| MakeStrongCredsAndVerifier | yes |  | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| MakeUnixName | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| MakeVersion | yes | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| mark | yes |  | n/a (memory allocator and garbage collector) |
| mark_all | yes |  | n/a (memory allocator and garbage collector) |
| mark_regs | yes |  | n/a (memory allocator and garbage collector) |
| mark_roots | yes |  | n/a (memory allocator and garbage collector) |
| MaskPosition | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| match | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| MemberFromString | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| MembershipCacheMaint | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| MergeAttributeSequences | yes | yes | checked (client attributes over defaults (tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, files_inside_a_deserialized_tree_take_their_places_and_a_data_file_makes_no_children)) |
| MergeAttrSeqsAndClear | yes | yes | checked (client attributes over defaults (tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, files_inside_a_deserialized_tree_take_their_places_and_a_data_file_makes_no_children)) |
| MidPosWithEnd | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| MidPosWithStart | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| NameFromString | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| new_hblk | yes |  | n/a (memory allocator and garbage collector) |
| new_local_address | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| NewPositionForEntry | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| NullAttribute | yes | yes | n/a (attribute sequence and status helpers) |
| OpenFIDtable | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| OrderingToAttr | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| our_bdt_read_abort |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_bdt_read_end |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_bdt_read_fill_buffer |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_bdt_read_init |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_bdt_write_abort |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_bdt_write_end |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_bdt_write_flush_buffer |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_bdt_write_init |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_cour_bdt_read |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_cour_bdt_write |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| pass_filter | yes | yes | n/a (older filter code, not called (pass_filter has no caller)) |
| PassFilter | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| password_prompt | yes | yes | n/a (debug and console printing) |
| PositionToAttr | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| PositionUnavailableError | yes | yes | read (InsertionError [positionUnavailable]: Drongo never runs out of positions) |
| PreAllocateAccelFileSeq | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| PrefixSpecialChars |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| PreForkCheckPointAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| Print_Bytes |  | yes | n/a (debug and console printing) |
| Print_Bytes_Bit |  | yes | n/a (debug and console printing) |
| Print_Bytes_Decimal |  | yes | n/a (debug and console printing) |
| Print_Bytes_Octal |  | yes | n/a (debug and console printing) |
| PrintAccelTable | yes | yes | n/a (debug and console printing) |
| printbytes | yes | yes | n/a (debug and console printing) |
| PrintDirTable | yes | yes | n/a (debug and console printing) |
| PrintEntry | yes | yes | n/a (debug and console printing) |
| PrintProperties | yes | yes | n/a (debug and console printing) |
| PrintStringName | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Process_Clr3_ErrorCodes | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| ProcessDirChildren | yes | yes | checked (read on a whole subtree for Copy and Serialize (Service::require_subtree)) |
| ProcessSimpleAuth | yes | yes | read (Auth service check, distinguished name) |
| ProcessStrongAuth | yes | yes | checked (credentialsExpired, verifierExpired past-only, reply verifier) |
| PromoteLock | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| PropagateSubtreeChanges | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| PurgeAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| put_attributes | yes | yes | checked (the attribute sequence) |
| put_contents | yes | yes | checked (content in segments, text LF to CR, last byte flag; symbolic link null (not copied)) |
| put_last_attribute_sequence | yes | yes | checked (List: each file in a next segment, empty last; depth, direction, ordering; unreadable subdirectories passed over (tests a_deep_list_gives_each_folder_then_its_contents_walking_each_level_in_the_scopes_direction, a_list_of_depth_zero_gives_nothing_and_a_count_of_zero_sets_no_limit); count overrun at depth>1 not copied) |
| put_last_segment | yes | yes | checked (List: each file in a next segment, empty last; depth, direction, ordering; unreadable subdirectories passed over (tests a_deep_list_gives_each_folder_then_its_contents_walking_each_level_in_the_scopes_direction, a_list_of_depth_zero_gives_nothing_and_a_count_of_zero_sets_no_limit); count overrun at depth>1 not copied) |
| put_mark_stack_bottom | yes |  | n/a (memory allocator and garbage collector) |
| put_null_contents | yes | yes | checked (empty last segment, TRUE) |
| put_number_of_children | yes | yes | checked (CARDINAL after the content) |
| put_segment | yes | yes | checked (List: each file in a next segment, empty last; depth, direction, ordering; unreadable subdirectories passed over (tests a_deep_list_gives_each_folder_then_its_contents_walking_each_level_in_the_scopes_direction, a_list_of_depth_zero_gives_nothing_and_a_count_of_zero_sets_no_limit); count overrun at depth>1 not copied) |
| put_version_in_handle | yes | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| raise | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| read_filter | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| ReadAccelFile | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| ReadAttributeFile | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ReadAttributeFilei | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ReadAttrPrtDebugInfo | yes | yes | n/a (debug and console printing) |
| ReadEntry | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| real_text_file_p | yes | yes | n/a (not called) |
| reclaim | yes |  | n/a (memory allocator and garbage collector) |
| RecordChildPid | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| RecordMainServerPid | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| RecordPid | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| recursive_enumeration | yes | yes | checked (List: each file in a next segment, empty last; depth, direction, ordering; unreadable subdirectories passed over (tests a_deep_list_gives_each_folder_then_its_contents_walking_each_level_in_the_scopes_direction, a_list_of_depth_zero_gives_nothing_and_a_count_of_zero_sets_no_limit); count overrun at depth>1 not copied) |
| register_file | yes | yes | n/a (not called or log plumbing) |
| RejectErrorToString |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| release | yes | yes | n/a (not called or log plumbing) |
| release_context_locks | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| ReleaseAllContextsLocks | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| ReleaseExclusiveImplicitLock | yes | yes | checked (implicit locks per call, fileInUse (Service::implicit; tests another_sessions_exclusive_lock_stops_reading_and_its_share_lock_stops_changing, serialize_checks_read_on_the_tree_before_its_sink_takes_a_null_one_and_stops_at_a_locked_file)) |
| ReleaseExclusiveLock | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| ReleaseSharedImplicitLock | yes | yes | checked (implicit locks per call, fileInUse (Service::implicit; tests another_sessions_exclusive_lock_stops_reading_and_its_share_lock_stops_changing, serialize_checks_read_on_the_tree_before_its_sink_takes_a_null_one_and_stops_at_a_locked_file)) |
| ReleaseSharedLock | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| remote_address | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| RemoveAttributeFromSequence | yes | yes | n/a (attribute sequence and status helpers) |
| RemoveEntry | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| RemoveNullAttributesFromSequence | yes | yes | n/a (attribute sequence and status helpers) |
| RenameHandles | yes | yes | read (handles follow a moved or renamed file (Service::moved)) |
| reset_continuance_timer | yes | yes | checked (3000 s idle ends the server process and its sessions; Continue 600 s) |
| ResetFIDInconsistent | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ResetLogAndFree | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| restore_context | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| restore_current_context | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| ReturnAccessError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnArgumentError | yes | yes | n/a (not called) |
| ReturnAttributeTypeError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnAttributeValueError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnAuthenticationError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnConnectionError | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| ReturnControlTypeError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnControlValueError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnHandleError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnInsertionError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnNoSuchProcedureValueError | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| ReturnRangeError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnScopeTypeError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnScopeValueError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnServiceError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnSessionError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnSpaceError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnTransferError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnUndefinedError | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| RPC_End_CleanUp | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| RPC_Start | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| rpc_Timeout | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| save_regs_in_stack | yes |  | n/a (memory allocator and garbage collector) |
| SaveAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| SaveExtAttributes | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| SaveFsSharedMemID | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| Search_For_Member |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| SegViolationSignalHandler | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| send_attributes | yes | yes | checked (List: each file in a next segment, empty last; depth, direction, ordering; unreadable subdirectories passed over (tests a_deep_list_gives_each_folder_then_its_contents_walking_each_level_in_the_scopes_direction, a_list_of_depth_zero_gives_nothing_and_a_count_of_zero_sets_no_limit); count overrun at depth>1 not copied) |
| serialize_file | yes | yes | checked (attributes, content (dir: .XNSDirContent or null), children count; read marked) |
| server_Filing5_ChangeAttributes | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| server_Filing5_ChangeControls | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| server_Filing5_Close | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| server_Filing5_Continue | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| server_Filing5_Copy | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| server_Filing5_Create | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| server_Filing5_Delete | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| server_Filing5_Deserialize | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| server_Filing5_establish_another | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| server_Filing5_Find | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| server_Filing5_GetAttributes | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| server_Filing5_GetControls | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| server_Filing5_List | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| server_Filing5_Logoff | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| server_Filing5_Logon | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| server_Filing5_Move | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| server_Filing5_Open | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| server_Filing5_Replace | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| server_Filing5_ReplaceBytes | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| server_Filing5_Retrieve | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| server_Filing5_RetrieveBytes | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| server_Filing5_Serialize | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| server_Filing5_Store | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| server_Filing5_UnifyAccessLists | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| ServerExit | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| ServerStart | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| set_access_to_defaulted | yes | yes | checked (defaulted lists shown expanded and marked (test a_file_access_list_decides_and_one_without_takes_its_directorys_default, unifying_access_lists_marks_each_file_that_had_its_own_as_modified)) |
| Set_CHS_Address | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| set_continuance_timer | yes | yes | checked (3000 s idle ends the server process and its sessions; Continue 600 s) |
| set_des_key_block | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| set_des_password | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| set_filedate_from_xns | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| set_key | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| Set_String_To_Lowercase | yes | yes | n/a (C library and string helpers) |
| SetAccessType | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| SetExclusiveImplicitLock | yes | yes | checked (implicit locks per call, fileInUse (Service::implicit; tests another_sessions_exclusive_lock_stops_reading_and_its_share_lock_stops_changing, serialize_checks_read_on_the_tree_before_its_sink_takes_a_null_one_and_stops_at_a_locked_file)) |
| SetExclusiveLock | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| SetFIDInconsistent | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| SetFileModeBit | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| SetGroupExecBit | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| SetNodeLimit | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| SetNodePath | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| SetNodeSize | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| SetSharedImplicitLock | yes | yes | checked (implicit locks per call, fileInUse (Service::implicit; tests another_sessions_exclusive_lock_stops_reading_and_its_share_lock_stops_changing, serialize_checks_read_on_the_tree_before_its_sink_takes_a_null_one_and_stops_at_a_locked_file)) |
| SetSharedLock | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| SetSizeLimit | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| SetWorldExecBit | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| setxnsuent | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ShiftAttrSeq | yes | yes | n/a (attribute sequence and status helpers) |
| ShowHostAddress | yes | yes | n/a (debug and console printing) |
| ShowService | yes | yes | n/a (debug and console printing) |
| SigChildSignalHandler | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| simple_directory_recursion | yes | yes | checked (UnifyAccessLists, Move and ChangeAttributes over a subtree (test unifying_access_lists_marks_each_file_that_had_its_own_as_modified)) |
| SortAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| start | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| StopServiceSignalHandler_Child | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| StopServiceSignalHandler_MainServer | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| StoreAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| str_to_bin | yes | yes | n/a (C library and string helpers) |
| strcmpci | yes | yes | n/a (C library and string helpers) |
| string_to_property | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| StringFromName | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| StringToAttr | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| StringToItem | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| stringtotype | yes | yes | n/a (C library and string helpers) |
| strinsert | yes | yes | n/a (C library and string helpers) |
| StripUnixPath | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| strong_key_does_not_exists | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| strtolower | yes | yes | n/a (C library and string helpers) |
| strtoupper | yes | yes | n/a (C library and string helpers) |
| SubtractRootSizes | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| SubtreeSizeUtility | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| sufficient_hb | yes |  | n/a (memory allocator and garbage collector) |
| SuspiciousXnsNameInEntry | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| TableEntryFilename | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| TempAttrToOrdering | yes | yes | read (Serialize normalises ordering and user-name attributes before writing (GetSerAttributes); not traced to values) |
| termset | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| TheOnlyPid | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| TimeStampCurrentContext | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| tl_mark | yes |  | n/a (memory allocator and garbage collector) |
| tl_mark_all | yes |  | n/a (memory allocator and garbage collector) |
| to_external_handle | yes | yes | checked (handles: invalid HandleError [invalid], null where disallowed [nullDisallowed] (Service::handle)) |
| toascii | yes |  | n/a (C library and string helpers) |
| ToLower |  | yes | n/a (C library and string helpers) |
| TPN_equal |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| TraverseSTTree | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| typetostring | yes | yes | n/a (C library and string helpers) |
| unix_raise | yes | yes | checked (host errno to Filing error (test a_host_error_becomes_the_filing_error_sds_raises_for_it)) |
| unix_to_xnstime | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| UnixToXnsName | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| UnixToXnsPathname | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| unlock_allocation_table | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| unlock_context | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| unlock_context_and_allocation | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| unlock_current_context | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| unlock_father | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| unlock_file_locks | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| UnMaskPosition | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| UnprefixSpecialChars |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| UnsetFileModeBit | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| UnsetGroupExecBit | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| UnsetWorldExecBit | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| UpdateAccessFromEntry | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| UpdateAttributeFile | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| UpdateContextAccessRights | yes | yes | checked (a handle's access control limits its rights (Service::effective; test a_handle_opened_for_reading_only_may_not_write_and_gets_its_controls_back_one_by_one)) |
| UpdateEntryInAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| UpdateEntryPosition | yes | yes | read (children kept in name, date or position order; Drongo orders each listing by the directory's ordering (test a_scope_ordering_orders_each_directory_and_a_descending_one_walks_it_backward)) |
| UpdateMembershipCache | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| UpdateUnixPathForFileID | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| uppercase | yes | yes | n/a (C library and string helpers) |
| uppercasen | yes | yes | n/a (C library and string helpers) |
| user_prompt | yes | yes | n/a (debug and console printing) |
| UserMatches | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| UserToAttr | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| verifier_from_context | yes | yes | checked (strong verifier kept per session, never refused after Logon (test a_session_is_known_by_its_token_whatever_verifier_comes_with_it)) |
| verifier_to_context | yes | yes | checked (strong verifier kept per session, never refused after Logon (test a_session_is_known_by_its_token_whatever_verifier_comes_with_it)) |
| VerifyLicence |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| WeLockedContext | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| WriteAttribute | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| xns_ctime | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| xns_to_unixtime | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| XNSCatFF00 | yes | yes | n/a (C library and string helpers) |
| XnsToUnixPathname | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| XOR_64_Bit |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| xor_block | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |

## fileservice-p10.v4: Filing 4 server (1050/1091)

Drongo: src/xns/filing

| Function | SDS 12 | SDS 14 | Status |
|---|---|---|---|
| AccelFileName | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| AccessListToAttr | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AccessListToAttr4 | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AccessListToAttr5 | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AcquireExclusiveImplicitLock | yes | yes | checked (implicit locks per call, fileInUse (Service::implicit; tests another_sessions_exclusive_lock_stops_reading_and_its_share_lock_stops_changing, serialize_checks_read_on_the_tree_before_its_sink_takes_a_null_one_and_stops_at_a_locked_file)) |
| AcquireSharedImplicitLock | yes | yes | checked (implicit locks per call, fileInUse (Service::implicit; tests another_sessions_exclusive_lock_stops_reading_and_its_share_lock_stops_changing, serialize_checks_read_on_the_tree_before_its_sink_takes_a_null_one_and_stops_at_a_locked_file)) |
| add_attr_seq_in_sequence | yes | yes | n/a (attribute sequence and status helpers) |
| Add_DBS_SecondaryProperty | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| add_hblklist | yes |  | n/a (memory allocator and garbage collector) |
| Add_SecondaryProperty |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| AddAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| AddAllExtAttributes | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| AddAttrInSequence | yes | yes | n/a (attribute sequence and status helpers) |
| addAttrSeqInPreallocSequence | yes | yes | n/a (attribute sequence and status helpers) |
| AddAttrToAttrRecord | yes | yes | n/a (attribute sequence and status helpers) |
| AddEntryChangeAttr | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddEntryCopy | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddEntryCreate | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddEntryDelete | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddEntryDeserialize | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddEntryInAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| AddEntryInTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| AddEntryInternal | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddEntryMove | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddEntryRename | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddEntryStore | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddFileInAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| AddGroupPropertyID | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| AddMember | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| AddRandomDiscrAttribute | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| affiche | yes |  | n/a (debug and console printing) |
| AllFilesUnique | yes | yes | checked (childrenUniquelyNamed, names compared without case (tests a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused, a_rename_keeping_the_name_keeps_the_version_and_a_unique_folder_does_not_count_the_file_itself)) |
| alloc_context | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| alloc_file_handle | yes | yes | checked (handles: invalid HandleError [invalid], null where disallowed [nullDisallowed] (Service::handle)) |
| alloc_file_handle0 | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| alloc_internal_file_handle | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| allocaobj | yes |  | n/a (memory allocator and garbage collector) |
| Allocate | yes | yes | n/a (memory allocator and garbage collector) |
| Allocate_Sequence_of_Unspecified | yes | yes | n/a (memory allocator and garbage collector) |
| AllocateFilterNode | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| AllocateSTNode | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| allochblk | yes |  | n/a (memory allocator and garbage collector) |
| allocobj | yes |  | n/a (memory allocator and garbage collector) |
| AreSimpleCredentialsValid | yes | yes | read (simple credentials checked with the Authentication Service, distinguished name from the Clearinghouse; Drongo checks in-process (ProcessSimpleAuth)) |
| ASCIItoInteger | yes | yes | n/a (C library and string helpers) |
| AssignNewPositionsForDir | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| AssignNewPositionsForTable | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| ATH_BUILD_KEY |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| ATH_DECRYPT_CBCC |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| ATH_ENCRYPT_CBCC |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| ATH_ENCRYPT_ECB |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| ATH_SET_ODD_PARITY |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| atoib |  | yes | n/a (C library and string helpers) |
| AttrDirAccess | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| AttrDirName | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| AttrFileAccess | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| AttrFileName | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| attribute_file_p | yes | yes | n/a (SDS attribute files; Drongo keeps attributes in .xns-attributes, hidden as clutter) |
| attribute_here | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| AttributeFileDate | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| AttrInAccelFile | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| AttrToAccessList | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToAccessList4 | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToAccessList5 | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToBoolean | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToCardinal | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToCHNameString | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToFileID | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToLongCardinal | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToOrdering | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToPosition | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToString | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToUser | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrTypeInSequence | yes | yes | n/a (attribute sequence and status helpers) |
| Auth_CredCheck | yes |  | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| Authentication2_ChangeSimpleKey | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| Authentication2_ChangeStrongKey | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| Authentication2_CheckSimpleCredentials | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| Authentication2_CreateSimpleKey | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| Authentication2_CreateStrongKey | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| Authentication2_DeleteSimpleKey | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| Authentication2_DeleteStrongKey | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| Authentication2_GetStrongCredentials | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| BackoutChanges | yes | yes | checked (a failed Store or Deserialize leaves nothing (test a_store_larger_than_memory_bulk_data_goes_to_disk_whole_and_an_abandoned_one_leaves_nothing)) |
| bd_check | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| bdt_error | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| bdt_sink_chservers | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| bdt_sink_servers | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| bdt_source_group_propid | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| bdt_termination_procedure | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| BooleanToAttr | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| BroadcastForServers | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| BuildAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| BuildFilterTree | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| BuildSTTree | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| BusErrorSignalHandler | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| Bytes_Copy |  | yes | n/a (C library and string helpers) |
| Cache_Get_Members | yes |  | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Cache_Online_CHS_Addresses | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Cache_Search_Member | yes |  | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Cache_Sink_CHSMembers | yes |  | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Cache_Sink_Doms | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Cache_Sink_Members | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Cache_Sink_Objects | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Cache_Sink_Orgs | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Cache_Sink_Servers | yes |  | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Cache_Sink_Services | yes |  | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Caching_CHSMembers | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Caching_Domains | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Caching_Members | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Caching_Objects | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Caching_Organizations | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Caching_Servers | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Caching_Services | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| cancel_continuance_timer | yes | yes | checked (3000 s idle ends the server process and its sessions; Continue 600 s) |
| CardinalToAttr | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| cbcc_decrypt | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| cbcc_encrypt | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| CH_ExpandName | yes |  | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| ch_name_from_strings | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| CH_NameToString | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| CH_StringToName | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| ChangeAttribute | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ChangeAttributesInAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| ChangeAttrInSequence | yes | yes | n/a (attribute sequence and status helpers) |
| ChangeEntry | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| ChangeExtAttribute | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ChangeLock | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| ChangeMultiAttributes | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ChangeMultiExtAttributes | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ChangeOrderingFieldInAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| ChangeValue | yes | yes | n/a (not called or log plumbing) |
| CHCS_AddSecondProperty |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| check_against_null_handle | yes | yes | checked (null directory HandleError [nullDisallowed] in Create, Copy, Replace, UnifyAccessLists) |
| check_child_process_global_data | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| check_configuration_file | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| check_configuration_file_time | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| check_destination | yes | yes | checked (Copy/Move into itself or below: InsertionError [loopInHierarchy]) |
| check_destination_old | yes | yes | n/a (not called) |
| check_for_forbidden_attributes | yes | yes | checked (per-procedure tables (filing::forbidden)) |
| check_locks | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| check_not_failure | yes | yes | n/a (attribute sequence and status helpers) |
| check_serialize_version | yes | yes | checked (Deserialize (docs/audit/filing.md; tests a_serialized_folder_deserializes_into_the_same_tree, files_inside_a_deserialized_tree_take_their_places_and_a_data_file_makes_no_children)) |
| check_session | yes | yes | checked (token only, verifier not checked; 3000 s idle (set_continuance_timer)) |
| CheckAccelTableAttrs | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| CheckAccessControl | yes | yes | checked (a handle's access control limits its rights (Service::effective; test a_handle_opened_for_reading_only_may_not_write_and_gets_its_controls_back_one_by_one)) |
| CheckAccessList | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| CheckAccessListAliases | yes | yes | n/a (not called (aliases resolved by IsMemberOfGroup)) |
| CheckAccessListGroups | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| CheckAccessListNames | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| CheckAccessRights | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| CheckAccessRightsToSubtree | yes | yes | checked (read on a whole subtree for Copy and Serialize (Service::require_subtree)) |
| checkAllChildrenPids | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| CheckAttribute | yes | yes | checked (no value: AttributeValueError [disallowed, type]) |
| CheckChildrenPids | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| CheckEffectiveAccess | yes | yes | checked (a handle's access control limits its rights (Service::effective; test a_handle_opened_for_reading_only_may_not_write_and_gets_its_controls_back_one_by_one)) |
| CheckEntryPosition | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| CheckFIDtableEntry | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| CheckFileSizeConsistency | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| CheckFsSharedMemID | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| CheckGracePeriod | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| CheckLimit | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| CheckMainServersPids | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| CheckMembershipCache | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| CheckOrderingAttr | yes | yes | read (Serialize normalises ordering and user-name attributes before writing (GetSerAttributes); not traced to values) |
| CheckOrderingAttrInSeq | yes | yes | read (Serialize normalises ordering and user-name attributes before writing (GetSerAttributes); not traced to values) |
| CheckoutLicense | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| CheckPartition |  | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| CheckPids | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| CheckPointAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| CheckPositionsInDir | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| CheckSimpleCredsWithAuthServer | yes | yes | read (simple credentials checked with the Authentication Service, distinguished name from the Clearinghouse; Drongo checks in-process (ProcessSimpleAuth)) |
| CheckUnixAccessRights | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| CheckUserNameAttr | yes | yes | read (Serialize normalises ordering and user-name attributes before writing (GetSerAttributes); not traced to values) |
| CheckUserNameAttrInSeq | yes | yes | read (Serialize normalises ordering and user-name attributes before writing (GetSerAttributes); not traced to values) |
| CheckXNSAccessRights | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| ChekAccelFileAttrSeq | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| ChekKeyParityBits | yes | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| childProcessTermination | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| CHServers_To_Address | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| CleanChildPid | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| CleanInternalHandles | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| CleanMainServerPid | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| CleanPid | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| Clear_Bytes |  | yes | n/a (C library and string helpers) |
| ClearAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| ClearDirTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| ClearFilterNode | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| Clearinghouse3_AddGroupProperty | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_AddItemProperty | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_AddMember | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_AddSelf | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ChangeItem | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_CreateAlias | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_CreateObject | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_DeleteAlias | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_DeleteMember | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_DeleteObject | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_DeleteProperty | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_DeleteSelf | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_IsMember | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListAliases | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListAliasesOf | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListDomain | yes |  | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListDomains |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListDomainServed | yes |  | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListDomainsServed |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListObjects | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListOrganizations | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListProperties | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_LookupObject | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_RetrieveAddresses | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_RetrieveItem | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_RetrieveMembers | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| ClearinghouseNameDefault | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| CloseAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| CloseFIDtable | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| cmpFID | yes | yes | n/a (C library and string helpers) |
| CmpnUnspecified | yes | yes | n/a (C library and string helpers) |
| Compare_Lower_String | yes | yes | n/a (C library and string helpers) |
| Compare_NSAddresses | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Compare_Server_With_Service | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Compare_Upper_String | yes | yes | n/a (C library and string helpers) |
| CompareMemberShip | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| ComparePosition | yes | yes | read (children kept in name, date or position order; Drongo orders each listing by the directory's ordering (test a_scope_ordering_orders_each_directory_and_a_descending_one_walks_it_backward)) |
| ComparePositionAttributes | yes | yes | read (children kept in name, date or position order; Drongo orders each listing by the directory's ordering (test a_scope_ordering_orders_each_directory_and_a_descending_one_walks_it_backward)) |
| comparfn | yes | yes | n/a (C library and string helpers) |
| complete_handle_from_pathname | yes | yes | checked (Open by fileID, name and version, pathname (Service::identify, parse_pathname; test open_in_a_directory_needs_a_name_pathname_or_file_id_and_passes_over_other_attributes, a_file_id_opens_its_file_whatever_parent_id_comes_with_it)) |
| CompleteAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| CompNameInAttrSequences | yes | yes | n/a (attribute sequence and status helpers) |
| CompStringAttributesCaseI | yes | yes | n/a (attribute sequence and status helpers) |
| compute_checksum | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ComputePosition | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| ConnectToNextCHS | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| ConnectToNextCHServers | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| console_message | yes | yes | n/a (debug and console printing) |
| continuance_expiration | yes | yes | checked (3000 s idle ends the server process and its sessions; Continue 600 s) |
| convert_access_entry_4to5 | yes | yes | checked (Filing 4 access set word) |
| convert_access_entry_5to4 | yes | yes | checked (Filing 4 access set word) |
| Convert_ASCII_TO_XCC |  | yes | n/a (password hashing helper) |
| convert_attribute_access_4to5 | yes | yes | checked (Filing 4 access sets and page sizes (test a_filing_4_client_gets_access_sets_and_sizes_in_pages)) |
| convert_attribute_access_5to4 | yes | yes | checked (Filing 4 access sets and page sizes (test a_filing_4_client_gets_access_sets_and_sizes_in_pages)) |
| convert_attribute_size_4to5 | yes | yes | checked (pages) |
| convert_attribute_size_5to4 | yes | yes | checked (pages, rounded up) |
| convert_attributes_4to5 | yes | yes | checked (Filing 4 access sets and page sizes (test a_filing_4_client_gets_access_sets_and_sizes_in_pages)) |
| convert_attributes_5to4 | yes | yes | checked (Filing 4 access sets and page sizes (test a_filing_4_client_gets_access_sets_and_sizes_in_pages)) |
| convert_buffer_to_cr | yes | yes | checked (text LF to CR on the way out; host file type from its first bytes (tests a_host_text_file_is_retrieved_with_line_feeds_as_carriage_returns_and_a_stored_one_as_stored, a_host_file_is_typed_by_its_first_bytes_and_made_by_nobody_in_particular)) |
| convert_buffer_to_lf | yes | yes | n/a (not called) |
| Convert_String_Pas_To_Blocks |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| copy_block | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| copy_data_file | yes | yes | checked (Copy (tests folders_move_and_copy_keep_their_contents_and_a_moved_file_keeps_its_id, replace_renews_created_and_a_copy_keeps_created_but_takes_the_next_version)) |
| copy_directory | yes | yes | checked (Copy (tests folders_move_and_copy_keep_their_contents_and_a_moved_file_keeps_its_id, replace_renews_created_and_a_copy_keeps_created_but_takes_the_next_version)) |
| copy_file | yes | yes | checked (Copy (tests folders_move_and_copy_keep_their_contents_and_a_moved_file_keeps_its_id, replace_renews_created_and_a_copy_keeps_created_but_takes_the_next_version)) |
| copy_string | yes | yes | n/a (C library and string helpers) |
| CopyAttribute | yes | yes | n/a (attribute sequence and status helpers) |
| CopyKnownAccessTypes | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| correct_key_parity | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| cour_addr_req | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_bdt_finish | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_bdt_fork | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_begin_passthru | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_begin_passthru_when_idle | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_client_request | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_close_conn | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_close_other_conns |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_del_value | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_end_passthru | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_enter_service | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_establish_conn | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_establish_service | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_get_ret | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_get_value | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_handoff_fork | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_open_fd | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_poll_service | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_quit_service | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_raise | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_raise_system_error |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_register_helper | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_rem_addr_req |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_reset_uid | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Cour_Retrieve_Item | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_retrieve_item | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_send_call | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_send_call_get_ret | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_send_noproc_return | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_send_return | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_server_countdown | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_set_value | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_special_handoff_fork |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_timer | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| CpynUnspecified | yes | yes | n/a (C library and string helpers) |
| CrashSignalHandler | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| Create_Strong_Key_From_Pas |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| Create_Strong_Service_Pas |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| CreateEmptyAttrFile | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| CreateUserGroup | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Deallocate | yes | yes | n/a (memory allocator and garbage collector) |
| DebugAttributeSequence | yes | yes | n/a (debug and console printing) |
| decrement_bdt_count | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| decrypt_block | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| DegradeLock | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| del_hblklist | yes |  | n/a (memory allocator and garbage collector) |
| delete_attribute_file | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| delete_data_file | yes | yes | checked (Delete: what the caller may write goes, the rest stays (test deleting_a_folder_removes_what_the_caller_may_write_and_keeps_the_rest_with_the_folder)) |
| delete_directory | yes | yes | checked (Delete: what the caller may write goes, the rest stays (test deleting_a_folder_removes_what_the_caller_may_write_and_keeps_the_rest_with_the_folder)) |
| delete_file | yes | yes | checked (Delete: what the caller may write goes, the rest stays (test deleting_a_folder_removes_what_the_caller_may_write_and_keeps_the_rest_with_the_folder)) |
| delete_file0 | yes | yes | checked (Delete: what the caller may write goes, the rest stays (test deleting_a_folder_removes_what_the_caller_may_write_and_keeps_the_rest_with_the_folder)) |
| delete_file1 | yes | yes | checked (Delete: what the caller may write goes, the rest stays (test deleting_a_folder_removes_what_the_caller_may_write_and_keeps_the_rest_with_the_folder)) |
| DeleteEntry | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| DeleteEntryInAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| DeleteEntryInternal | yes | yes | checked (Delete: what the caller may write goes, the rest stays (test deleting_a_folder_removes_what_the_caller_may_write_and_keeps_the_rest_with_the_folder)) |
| DeleteFileID | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| DeleteFileIDFromPath | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| DeleteFileInAccFile | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| DeleteMember | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| DeletePartiallyCreatedFiles | yes | yes | checked (a failed Store or Deserialize leaves nothing (test a_store_larger_than_memory_bulk_data_goes_to_disk_whole_and_an_abandoned_one_leaves_nothing)) |
| DeleteSingleEntry | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| DeleteSubTree | yes | yes | checked (Delete: what the caller may write goes, the rest stays (test deleting_a_folder_removes_what_the_caller_may_write_and_keeps_the_rest_with_the_folder)) |
| DeleteTree | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| deserialize_contents | yes | yes | checked (Deserialize (docs/audit/filing.md; tests a_serialized_folder_deserializes_into_the_same_tree, files_inside_a_deserialized_tree_take_their_places_and_a_data_file_makes_no_children)) |
| deserialize_data_file | yes | yes | checked (Deserialize (docs/audit/filing.md; tests a_serialized_folder_deserializes_into_the_same_tree, files_inside_a_deserialized_tree_take_their_places_and_a_data_file_makes_no_children)) |
| deserialize_directory | yes | yes | checked (directory content kept, children made) |
| deserialize_file | yes | yes | checked (Deserialize (docs/audit/filing.md; tests a_serialized_folder_deserializes_into_the_same_tree, files_inside_a_deserialized_tree_take_their_places_and_a_data_file_makes_no_children)) |
| deserialize_main_file | yes | yes | checked (Deserialize (docs/audit/filing.md; tests a_serialized_folder_deserializes_into_the_same_tree, files_inside_a_deserialized_tree_take_their_places_and_a_data_file_makes_no_children)) |
| DetachChildServer | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| DisplayAccessEntry | yes | yes | n/a (debug and console printing) |
| DisplayAccessList | yes | yes | n/a (debug and console printing) |
| DisplayAttribute | yes | yes | n/a (debug and console printing) |
| DisplayAttributeFile | yes | yes | n/a (debug and console printing) |
| DisplayAttributeInFile | yes | yes | n/a (debug and console printing) |
| DisplayAttributeSequence | yes | yes | n/a (debug and console printing) |
| DomainNameFromString | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| DummyLinkerFooler | yes | yes | n/a (memory allocator and garbage collector) |
| DuplicateAttribute | yes | yes | n/a (attribute sequence and status helpers) |
| DuplicateAttrSequence | yes | yes | n/a (attribute sequence and status helpers) |
| DuplicatePosition | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| ecb_decrypt | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| ecb_decrypt_sequence | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| ecb_encrypt | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| ecb_encrypt_sequence | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| encrypt_block | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| EndRPCCheckPointAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| endxnsuent | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| enumerate_directory | yes | yes | checked (List: each file in a next segment, empty last; depth, direction, ordering; unreadable subdirectories passed over (tests a_deep_list_gives_each_folder_then_its_contents_walking_each_level_in_the_scopes_direction, a_list_of_depth_zero_gives_nothing_and_a_count_of_zero_sets_no_limit); count overrun at depth>1 not copied) |
| equal_fid | yes | yes | n/a (C library and string helpers) |
| equal_inode | yes | yes | n/a (C library and string helpers) |
| equal_verifier | yes | yes | checked (strong verifier kept per session, never refused after Logon (test a_session_is_known_by_its_token_whatever_verifier_comes_with_it)) |
| etext | yes |  | n/a (memory allocator and garbage collector) |
| EvalBoolAgainstBoolAttr | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| EvalBooleanOp | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| EvalCardAgainstCardAttr | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| EvalDateAgainstDateAttr | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| EvalLongCaAgainstLongCaAttr | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| EvalLongCardinalOp | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| EvalPosAgainstPosAttr | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| EvalStringAgainstCHNameAttr | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| EvalStringAgainstStringAttr | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| EvalStringOp | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| EvaluateFilter | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| EvaluateFilterLeafNode | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| evalue_date_filter | yes | yes | n/a (older filter code, not called (pass_filter has no caller)) |
| evalue_filter | yes | yes | n/a (older filter code, not called (pass_filter has no caller)) |
| evalue_name_filter | yes | yes | n/a (older filter code, not called (pass_filter has no caller)) |
| evalue_position_filter | yes | yes | n/a (older filter code, not called (pass_filter has no caller)) |
| evalue_type_filter | yes | yes | n/a (older filter code, not called (pass_filter has no caller)) |
| evalue_version_filter | yes | yes | n/a (older filter code, not called (pass_filter has no caller)) |
| EvalVersionAgainstVersionAttr | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| ExistInAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| Expand_DomainName | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| expand_hp | yes |  | n/a (memory allocator and garbage collector) |
| Expand_Name | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| ExpandDefaultedAccessListAttr | yes | yes | checked (defaulted lists shown expanded and marked (test a_file_access_list_decides_and_one_without_takes_its_directorys_default, unifying_access_lists_marks_each_file_that_had_its_own_as_modified)) |
| ExpandUnixPath | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ExtractAttributeFromSequence | yes | yes | n/a (attribute sequence and status helpers) |
| FetchExtAttribute | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| FileDate | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| FileDirName | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| FileIDToAttr | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| FileNameFromPathname | yes | yes | checked (Open by fileID, name and version, pathname (Service::identify, parse_pathname; test open_in_a_directory_needs_a_name_pathname_or_file_id_and_passes_over_other_attributes, a_file_id_opens_its_file_whatever_parent_id_comes_with_it)) |
| FileUnique | yes | yes | checked (childrenUniquelyNamed, names compared without case (tests a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused, a_rename_keeping_the_name_keeps_the_version_and_a_unique_folder_does_not_count_the_file_itself)) |
| FileUnique2 |  | yes | checked (childrenUniquelyNamed, names compared without case (tests a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused, a_rename_keeping_the_name_keeps_the_version_and_a_unique_folder_does_not_count_the_file_itself)) |
| Filing4_ChangeAttributes | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing4_ChangeAttributes_Server |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_ChangeAttributes_Stub |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_ChangeControls | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing4_ChangeControls_Server |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_ChangeControls_Stub |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Close | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing4_Close_Server |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Close_Stub |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Continue | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing4_Continue_Server |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Continue_Stub |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Copy | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing4_Copy_Server |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Copy_Stub |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Create | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing4_Create_Server |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Create_Stub |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Delete | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing4_Delete_Server |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Delete_Stub |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Deserialize | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing4_Deserialize_Server |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Deserialize_Stub |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Find | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing4_Find_Server |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Find_Stub |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_GetAttributes | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing4_GetAttributes_Server |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_GetAttributes_Stub |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_GetControls | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing4_GetControls_Server |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_GetControls_Stub |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_List | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing4_List_Server |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_List_Stub |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Logoff | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing4_Logoff_Server |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Logoff_Stub |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Logon | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing4_Logon_Server |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Logon_Stub |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Move | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing4_Move_Server |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Move_Stub |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Open | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing4_Open_Server |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Open_Stub |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Replace | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing4_Replace_Server |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Replace_Stub |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_ReplaceBytes | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing4_ReplaceBytes_Server |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_ReplaceBytes_Stub |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Retrieve | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing4_Retrieve_Server |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Retrieve_Stub |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_RetrieveBytes | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing4_RetrieveBytes_Server |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_RetrieveBytes_Stub |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Serialize | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing4_Serialize_Server |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Serialize_Stub |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Server |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Store | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing4_Store_Server |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_Store_Stub |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_UnifyAccessLists | yes |  | n/a (Filing client stubs linked in, not called by the server) |
| Filing4_UnifyAccessLists_Server |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| Filing4_UnifyAccessLists_Stub |  | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| FillupStrWithChsName | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| FilterAttrSequence | yes | yes | n/a (attribute sequence and status helpers) |
| FilterInAccelerator | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| FilterToFilterLeaveNode | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| find_address | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Find_CHS_CB_From_NSAddress | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Find_CHServer_CB_From_Name | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Find_Domain_CB | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| find_if_is_directory | yes | yes | checked (Open by fileID, name and version, pathname (Service::identify, parse_pathname; test open_in_a_directory_needs_a_name_pathname_or_file_id_and_passes_over_other_attributes, a_file_id_opens_its_file_whatever_parent_id_comes_with_it)) |
| Find_Organization_CB | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| find_recursive_enumeration | yes | yes | checked (Find: first file passing, looking inside folders that fail (test find_passes_over_a_folder_that_fails_the_filter_but_looks_inside_it)) |
| Find_Server_CB_From_Name | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Find_Server_CB_From_NSAddress | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Find_Service_CB_From_Name | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Find_Service_CB_From_NSAddress | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| FindAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| FindEntryInAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| FindVersionNumber |  | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| FlushAndClose | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| found_file | yes | yes | checked (Find: first file passing, looking inside folders that fail (test find_passes_over_a_folder_that_fails_the_filter_but_looks_inside_it)) |
| Free_CHServer_CB | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| free_context | yes | yes | read (frees the context's file locks (free_file_locks)) |
| Free_Domain_CB | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| free_file_locks | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| Free_Organization_CB | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Free_Server_CB | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Free_Service_CB | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| FreeExtAttributes | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| FreeFilterNode | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| FreeFilterTree | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| freehblk | yes |  | n/a (memory allocator and garbage collector) |
| from_external_handle | yes | yes | checked (handles: invalid HandleError [invalid], null where disallowed [nullDisallowed] (Service::handle)) |
| fs_alloc_stats | yes | yes | n/a (memory allocator and garbage collector) |
| fs_bdt_read_end | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| fs_bdt_read_fill_buffer | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| fs_bdt_read_init | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| fs_bdt_write_end | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| fs_bdt_write_flush_buffer | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| fs_bdt_write_init | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| FS_ChangeAttributes | yes | yes | checked (unchanged name/version dropped, rights, fileInUse, childrenUniquelyNamed) |
| FS_ChangeControls | yes | yes | checked (only the named controls change; promote/degrade fileInUse; invalid lock and access rebuild not copied) |
| FS_Close | yes | yes | checked (temporary file deleted) |
| FS_Continue | yes | yes | checked (600 s) |
| FS_Copy | yes | yes | checked (null file or destination nullDisallowed, directoryRequired, add, read on subtree, loop; controls checked first (SDS after the copy: not copied)) |
| fs_cour_bdt_read | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| fs_cour_bdt_write | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| FS_Create | yes | yes | checked (forbidden, null directory nullDisallowed, add, directoryRequired, attributes, then controls (bad one unmakes the file)) |
| FS_Delete | yes | yes | checked (write on file, remove on parent, fileInUse) |
| FS_Deserialize | yes | yes | checked (forbidden, null directory AccessError, add; defaults then serialized then call's attributes; directory content kept; tree checked whole before anything made) |
| FS_Find | yes | yes | checked (read on directory, then a directory, then scope; first file passing; controls ignored by SDS (not copied: Drongo applies them)) |
| FS_GetAttributes | yes | yes | checked (read on file or parent, defaulted lists expanded) |
| FS_GetControls | yes | yes | checked (access control = caller's rights) |
| FS_List | yes | yes | checked (read on directory, immediate only, unreadable subdirectories skipped) |
| FS_Logoff | yes | yes | checked (check_session, free_context (locks only); temporaries stay) |
| FS_Logon | yes | yes | checked (unknown volume serviceUnavailable; strong verifier 36000 s, ticks+1 returned (carry into time)) |
| FS_Move | yes | yes | checked (null file nullDisallowed, destination directoryRequired, fileInUse, add, read+write, remove on parent, loop) |
| FS_Open | yes | yes | checked (missing fileID, directoryRequired, fileID/name/pathname order, locks fileInUse) |
| FS_Replace | yes | yes | checked (forbidden, null source returns, not immediate TransferError, then null handle and write; directory content replaced) |
| FS_ReplaceBytes | yes | yes | checked (null and not-immediate source before the handle; write; Filing 4 end of file 0x1FFFFFFF) |
| FS_Retrieve | yes | yes | checked (null sink returns before read; immediate only; LF to CR for text; directory content) |
| FS_RetrieveBytes | yes | yes | checked (null sink before read; range unreasonable, fileDamaged; Filing 4 end of file 0x1FFFFFFF) |
| FS_Serialize | yes | yes | checked (subtree read first, null sink returns, each file share-locked, read marked) |
| fs_stat | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| FS_Store | yes | yes | checked (forbidden, null source null handle, immediate only, add; directory content kept; controls checked first (SDS after the file is stored: not copied)) |
| fs_strtok | yes | yes | n/a (C library and string helpers) |
| FS_UnifyAccessLists | yes | yes | checked (descendants defaulted) |
| garbage_collect_contexts | yes | yes | n/a (memory allocator and garbage collector) |
| GarbageCollectEntry | yes | yes | n/a (membership cache upkeep) |
| gc_free | yes |  | n/a (memory allocator and garbage collector) |
| gc_init | yes |  | n/a (memory allocator and garbage collector) |
| gc_malloc | yes |  | n/a (memory allocator and garbage collector) |
| gc_malloc_atomic | yes |  | n/a (memory allocator and garbage collector) |
| gc_printf | yes |  | n/a (memory allocator and garbage collector) |
| gc_realloc | yes |  | n/a (memory allocator and garbage collector) |
| gcollect | yes |  | n/a (memory allocator and garbage collector) |
| get_attribute_in_sequence_from_type | yes | yes | n/a (attribute sequence and status helpers) |
| get_auth_err_msg | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| get_auth_pblm_msg | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| get_bdt_segment | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| get_children_uniquely_named_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| Get_CHS_Members | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| get_created_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| get_current_sp | yes |  | n/a (memory allocator and garbage collector) |
| get_data_filename | yes | yes | checked (directory content in .XNSDirContent (Drongo .xns-content)) |
| get_default_access_list_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| get_default_checksum_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| get_default_is_temporaty_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| get_default_type_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| get_des_key_block | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| get_directory_name | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| get_distinguished_name | yes | yes | read (simple credentials checked with the Authentication Service, distinguished name from the Clearinghouse; Drongo checks in-process (ProcessSimpleAuth)) |
| get_file_handle | yes | yes | checked (handles: invalid HandleError [invalid], null where disallowed [nullDisallowed] (Service::handle)) |
| get_filed_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| get_handle_from_fid | yes | yes | checked (Open by fileID, name and version, pathname (Service::identify, parse_pathname; test open_in_a_directory_needs_a_name_pathname_or_file_id_and_passes_over_other_attributes, a_file_id_opens_its_file_whatever_parent_id_comes_with_it)) |
| get_is_directory | yes | yes | checked (numberOfChildren, isDirectory, parentID, ordering attributes (Service::attribute)) |
| get_max_filename_length | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| get_modification_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| get_name | yes | yes | checked (Open by fileID, name and version, pathname (Service::identify, parse_pathname; test open_in_a_directory_needs_a_name_pathname_or_file_id_and_passes_over_other_attributes, a_file_id_opens_its_file_whatever_parent_id_comes_with_it)) |
| get_null_handle | yes | yes | checked (handles: invalid HandleError [invalid], null where disallowed [nullDisallowed] (Service::handle)) |
| get_null_read_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| get_null_subtreesizelimit_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| get_ordering_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| get_position_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| get_read_attributes | yes | yes | checked (Create/Store/Deserialize defaults and read marks (filing::create; tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing)) |
| get_service_root | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| get_strong_verifier | yes |  | checked (strong verifier kept per session, never refused after Logon (test a_session_is_known_by_its_token_whatever_verifier_comes_with_it)) |
| get_tty | yes | yes | n/a (debug and console printing) |
| get_unix_pathname | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| get_version | yes | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| Get_XNS_User | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| GetAccessType | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| GetAllAttributes | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetAllExtAttributes | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetAllUnixFileAttributes | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetAttrFileSize | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetAttribute | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetAttributesInAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| GetAttrInSequence | yes | yes | n/a (attribute sequence and status helpers) |
| GetAttrInSequence0 | yes | yes | n/a (attribute sequence and status helpers) |
| GetAttrInSequence1 | yes | yes | n/a (attribute sequence and status helpers) |
| GetCalsType | yes | yes | checked (text LF to CR on the way out; host file type from its first bytes (tests a_host_text_file_is_retrieved_with_line_feeds_as_carriage_returns_and_a_stored_one_as_stored, a_host_file_is_typed_by_its_first_bytes_and_made_by_nobody_in_particular)) |
| GetChildrenCount | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| GetContextAccessRights | yes | yes | checked (a handle's access control limits its rights (Service::effective; test a_handle_opened_for_reading_only_may_not_write_and_gets_its_controls_back_one_by_one)) |
| GetCurrentUser | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetDataFile | yes | yes | checked (directory content file) |
| GetDirectoryTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| GetEmptyAttributeSequence | yes | yes | n/a (attribute sequence and status helpers) |
| GetEntryPosition | yes | yes | read (children kept in name, date or position order; Drongo orders each listing by the directory's ordering (test a_scope_ordering_orders_each_directory_and_a_descending_one_walks_it_backward)) |
| GetExplicitAccessList | yes | yes | checked (defaulted lists shown expanded and marked (test a_file_access_list_decides_and_one_without_takes_its_directorys_default, unifying_access_lists_marks_each_file_that_had_its_own_as_modified)) |
| GetExtAttribute | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetFIDkeyFromUnixPath | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetFileDrawer | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| GetFileIDFromUnixPath | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetFileIDFromUnixPathInternal | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetFileRandomDiscr | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetFilterAttributes | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| GetFilterAttributeTypes | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| GetFirstPosition | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| GetFsSharedMemID | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| GetGlobalChildrenCount | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| GetHashKey |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| GetHighestVersion | yes | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| GetHighestVersionFromPath | yes | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| GetID | yes | yes | n/a (not called or log plumbing) |
| GetLastModifiedTime | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetLastPosition | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| GetLimitFromNode | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| GetLowestVersion | yes | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| GetLowestVersionFromPath | yes | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| GetMainServersCount | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| GetMidPosition | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| GetMultiAttributes | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetMultiExtAttributes | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetMultiUnixFileAttributes | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetNameVersion | yes | yes | checked (Open by fileID, name and version, pathname (Service::identify, parse_pathname; test open_in_a_directory_needs_a_name_pathname_or_file_id_and_passes_over_other_attributes, a_file_id_opens_its_file_whatever_parent_id_comes_with_it)) |
| GetNbOfSharedLocks | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| GetNbOfSubFilesUsed | yes | yes | checked (other sessions' handles on a file or under it: fileInUse (Service::in_use)) |
| GetNbOfUses | yes | yes | checked (other sessions' handles on a file or under it: fileInUse (Service::in_use)) |
| GetNetworkAddress | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| GetNumberOfChildren | yes | yes | checked (numberOfChildren, isDirectory, parentID, ordering attributes (Service::attribute)) |
| GetOperationLogSize | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| GetOrderingAttr | yes | yes | checked (numberOfChildren, isDirectory, parentID, ordering attributes (Service::attribute)) |
| GetOrderingType | yes | yes | checked (numberOfChildren, isDirectory, parentID, ordering attributes (Service::attribute)) |
| GetParent | yes | yes | checked (numberOfChildren, isDirectory, parentID, ordering attributes (Service::attribute)) |
| GetParentName | yes | yes | checked (numberOfChildren, isDirectory, parentID, ordering attributes (Service::attribute)) |
| GetPathFromNode | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| GetPidsCount | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| GetPositionInAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| GetSerAttributes | yes | yes | checked (kept/dropped attributes (serial::KEPT, DROPPED)) |
| GetSerInterpretedAttributes | yes | yes | checked (kept attributes by version (serial::KEPT, KEPT_V2)) |
| GetSizeFromNode | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| GetSizeLimit | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| GetStoredSize | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| GetSubtreeSizeFromAttr | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| GetSubtreeSizeFromFile | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| getunix_name | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| getunix_name_NoClose | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| getunix_name_real | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetUnixEquivalentUser | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetUnixErrMsg | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetUnixFile_type | yes | yes | checked (text LF to CR on the way out; host file type from its first bytes (tests a_host_text_file_is_retrieved_with_line_feeds_as_carriage_returns_and_a_stored_one_as_stored, a_host_file_is_typed_by_its_first_bytes_and_made_by_nobody_in_particular)) |
| GetUnixFileAttribute | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetUnixFileFromXnsName | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetUnixPathFromFileID | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetVersion | yes | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| getXNSuser | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| getxnsuser_ent | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| grab_context | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| Hash_Pas |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| hashpass | yes | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| hex_val | yes | yes | n/a (C library and string helpers) |
| HighestVersion | yes | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| holdsigs | yes |  | n/a (C library and string helpers) |
| iGetNbOfSharedLocks | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| iGetNbOfSubFilesUsed | yes | yes | checked (other sessions' handles on a file or under it: fileInUse (Service::in_use)) |
| iGetNbOfUses | yes | yes | checked (other sessions' handles on a file or under it: fileInUse (Service::in_use)) |
| iIsExclusivelyLocked | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| increment_bdt_count_and_fork | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Init_CHServers | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| init_context | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| init_context_area | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| Init_Domains | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| init_file_handle | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| init_hblklist | yes |  | n/a (memory allocator and garbage collector) |
| init_multi_calls | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Init_Organizations | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Init_Servers | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Init_Services | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| init_size_map | yes |  | n/a (memory allocator and garbage collector) |
| InitAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| InitAccess | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| InitContextLockFlags | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| InitializeScavLog | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| InitilizeOpLog | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| InitPidsArray | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| InsertEntryAfter | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| InsertEntryBefore | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| InsertEntryByDate | yes | yes | read (children kept in name, date or position order; Drongo orders each listing by the directory's ordering (test a_scope_ordering_orders_each_directory_and_a_descending_one_walks_it_backward)) |
| InsertEntryByName | yes | yes | read (children kept in name, date or position order; Drongo orders each listing by the directory's ordering (test a_scope_ordering_orders_each_directory_and_a_descending_one_walks_it_backward)) |
| InsertEntryByPosition | yes | yes | read (children kept in name, date or position order; Drongo orders each listing by the directory's ordering (test a_scope_ordering_orders_each_directory_and_a_descending_one_walks_it_backward)) |
| InsertEntryInTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| interprete_authentication_error | yes | yes | read (simple credentials checked with the Authentication Service, distinguished name from the Clearinghouse; Drongo checks in-process (ProcessSimpleAuth)) |
| interprete_authentication_problem | yes | yes | read (simple credentials checked with the Authentication Service, distinguished name from the Clearinghouse; Drongo checks in-process (ProcessSimpleAuth)) |
| interprete_controls | yes | yes | checked (defaults lock none, timeout 20, all access; invalid lock or access type ControlValueError [illegal, type]) |
| interprete_file_attributes_for_store | yes | yes | checked (unique names, missing name, limit) |
| interprete_scope | yes | yes | checked (defaults count 177777B, depth 1, forward, all; last of each type counts (test a_scope_takes_the_last_of_each_kind_a_zero_depth_and_an_ordering)) |
| invisible_file_p | yes | yes | checked (.XNSDirContent and attribute files are no children (tree::is_clutter)) |
| iRenameHandles | yes | yes | read (handles follow a moved or renamed file (Service::moved)) |
| is_correct_login | yes |  | n/a (not called or log plumbing) |
| is_current_context_locked | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| is_failure | yes | yes | n/a (attribute sequence and status helpers) |
| Is_Member | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| is_not_failure | yes | yes | n/a (attribute sequence and status helpers) |
| is_not_success | yes | yes | n/a (attribute sequence and status helpers) |
| is_service_root | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| is_success | yes | yes | n/a (attribute sequence and status helpers) |
| is_symbolic_link | yes | yes | read (RetrieveBytes on a symbolic link RangeError [unreasonable], Serialize sends null content; Drongo makes no links) |
| is_type | yes | yes | checked (text LF to CR on the way out; host file type from its first bytes (tests a_host_text_file_is_retrieved_with_line_feeds_as_carriage_returns_and_a_stored_one_as_stored, a_host_file_is_typed_by_its_first_bytes_and_made_by_nobody_in_particular)) |
| is_unix_directory | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| IsAccessTypeKnown | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| isalnum | yes |  | n/a (C library and string helpers) |
| isalpha | yes |  | n/a (C library and string helpers) |
| isascii | yes |  | n/a (C library and string helpers) |
| iscntrl | yes |  | n/a (C library and string helpers) |
| isdigit | yes |  | n/a (C library and string helpers) |
| IsExclusivelyLocked | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| IsExplicitName | yes | yes | checked (Open by fileID, name and version, pathname (Service::identify, parse_pathname; test open_in_a_directory_needs_a_name_pathname_or_file_id_and_passes_over_other_attributes, a_file_id_opens_its_file_whatever_parent_id_comes_with_it)) |
| isExtAttr | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| IsFsSharedMemIDValid | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| isgraph | yes |  | n/a (C library and string helpers) |
| islower | yes |  | n/a (C library and string helpers) |
| IsMasterKey | yes | yes | read (master-key backdoor: deliberate deviation, not copied) |
| IsMediumFull | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| IsMember | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| IsMember_NoAlias | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| IsMemberOfGroup | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| IsMembershipCacheEntry | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| IsNullCompInChName | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| IsNullCompInChNameStr | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| isprint | yes |  | n/a (C library and string helpers) |
| ispunct | yes |  | n/a (C library and string helpers) |
| isspace | yes |  | n/a (C library and string helpers) |
| isupper | yes |  | n/a (C library and string helpers) |
| IsUserAttrType | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| IsVolumeOnline | yes | yes | read (an offline volume: Logon ServiceError [serviceUnavailable] (FS_Logon)) |
| isxdigit | yes |  | n/a (C library and string helpers) |
| IsXnsAsciiFile | yes | yes | checked (text LF to CR on the way out; host file type from its first bytes (tests a_host_text_file_is_retrieved_with_line_feeds_as_carriage_returns_and_a_stored_one_as_stored, a_host_file_is_typed_by_its_first_bytes_and_made_by_nobody_in_particular)) |
| ItemToString | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| l_allfeat | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_any_set | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_asc_date | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_basic_conn | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_bin_date | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_br | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_check | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_checkoff | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_cksum_ok | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_clr_rcv_queue |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_conn_msg | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_connect | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_connect_port |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_crypt | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_date | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_extract_date | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_featon | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_get_cksum | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_get_date | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_get_id | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_get_k_ver | yes |  | n/a (FLEXlm software licensing (out of scope)) |
| l_get_lfile |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_get_port |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_getattr | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_getattr_init | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_getexp | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_getid_type | yes |  | n/a (FLEXlm software licensing (out of scope)) |
| l_handshake | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_hbs | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_host | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_init_file | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_int_month | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_k_check | yes |  | n/a (FLEXlm software licensing (out of scope)) |
| l_kern_peek | yes |  | n/a (FLEXlm software licensing (out of scope)) |
| l_key | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_lfclose |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_lfgets |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_lfseek |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_master_list | yes |  | n/a (FLEXlm software licensing (out of scope)) |
| l_master_list_lfp |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_modify | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_movelong | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_msg_cksum | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_msgrdy | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_open_file | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_parse_feature_line | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_parse_server_line | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_rcvheart | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_rcvmsg | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_rcvmsg_type |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_read_lfile |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_select_one | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_sndmsg | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_start_ok | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_str_crypt | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_str_dcrypt | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_string_key | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_upgrade_feat | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_zinit | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lis_getunitid |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_auth_data | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_check | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_checkout | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_disconn | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_display | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_errstring | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_flush_config | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_get_config | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_gethostid | yes |  | n/a (FLEXlm software licensing (out of scope)) |
| lm_getid_type |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_hostname | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_idle | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_init | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_lic_where | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_master_list |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_next_conf | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_perror | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_set_attr | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_setup | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_status | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_test_conf | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_timer | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_username | yes | yes | n/a (FLEXlm software licensing (out of scope)) |
| load_configuration_file | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| local_address | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| local_address_with_net | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| lock_allocation_table | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| lock_context | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| lock_context_and_allocation | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| lock_father | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| lock_file_locks | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| LockFile | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| LongCardinalToAttr | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| Lookup_CHServers_Address | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Lookup_WellKnown_CHServers | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| LookupDistinguishedName | yes | yes | read (simple credentials checked with the Authentication Service, distinguished name from the Clearinghouse; Drongo checks in-process (ProcessSimpleAuth)) |
| LookupServiceRoot | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| lowercase | yes | yes | n/a (C library and string helpers) |
| lowercasen | yes | yes | n/a (C library and string helpers) |
| LowestVersion | yes | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| lu_getdtablesize |  | yes | n/a (C library and string helpers) |
| lu_gethostid |  | yes | n/a (C library and string helpers) |
| main | yes | yes | **open** |
| make_control_sequence | yes | yes | checked (a handle's access control limits its rights (Service::effective; test a_handle_opened_for_reading_only_may_not_write_and_gets_its_controls_back_one_by_one)) |
| MakeAttributesWithTypes | yes | yes | n/a (attribute sequence and status helpers) |
| MakeAuth1SimCredsVer | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| MakeDataFileName | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| MakeDirectoryName | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| MakeEntryFromAttributes | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| MakeEntryFromFile | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| MakeFileName | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| MakeLocalAddressString | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| MakeOplogPath | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| MakeScavLogPath | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| MakeSimCredsAndVer | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| MakeSimCredsVer | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| MakeSimpleCredsAndVerifier | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| MakeStrongCredsAndVerifier | yes |  | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| MakeUnixName | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| MakeVersion | yes | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| mark | yes |  | n/a (memory allocator and garbage collector) |
| mark_all | yes |  | n/a (memory allocator and garbage collector) |
| mark_regs | yes |  | n/a (memory allocator and garbage collector) |
| mark_roots | yes |  | n/a (memory allocator and garbage collector) |
| MaskPosition | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| match | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| MemberFromString | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| MembershipCacheMaint | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| MergeAttributeSequences | yes | yes | checked (client attributes over defaults (tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, files_inside_a_deserialized_tree_take_their_places_and_a_data_file_makes_no_children)) |
| MergeAttrSeqsAndClear | yes | yes | checked (client attributes over defaults (tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, files_inside_a_deserialized_tree_take_their_places_and_a_data_file_makes_no_children)) |
| MidPosWithEnd | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| MidPosWithStart | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| NameFromString | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| new_hblk | yes |  | n/a (memory allocator and garbage collector) |
| new_local_address | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| NewPositionForEntry | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| NullAttribute | yes | yes | n/a (attribute sequence and status helpers) |
| OpenFIDtable | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| OrderingToAttr | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| our_bdt_read_abort |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_bdt_read_end |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_bdt_read_fill_buffer |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_bdt_read_init |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_bdt_write_abort |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_bdt_write_end |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_bdt_write_flush_buffer |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_bdt_write_init |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_cour_bdt_read |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_cour_bdt_write |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| pass_filter | yes | yes | n/a (older filter code, not called (pass_filter has no caller)) |
| PassFilter | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| password_prompt | yes | yes | n/a (debug and console printing) |
| PositionToAttr | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| PositionUnavailableError | yes | yes | read (InsertionError [positionUnavailable]: Drongo never runs out of positions) |
| PreAllocateAccelFileSeq | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| PrefixSpecialChars |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| PreForkCheckPointAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| Print_Bytes |  | yes | n/a (debug and console printing) |
| Print_Bytes_Bit |  | yes | n/a (debug and console printing) |
| Print_Bytes_Decimal |  | yes | n/a (debug and console printing) |
| Print_Bytes_Octal |  | yes | n/a (debug and console printing) |
| PrintAccelTable | yes | yes | n/a (debug and console printing) |
| printbytes | yes | yes | n/a (debug and console printing) |
| PrintDirTable | yes | yes | n/a (debug and console printing) |
| PrintEntry | yes | yes | n/a (debug and console printing) |
| PrintProperties | yes | yes | n/a (debug and console printing) |
| PrintStringName | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Process_Clr3_ErrorCodes | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| ProcessDirChildren | yes | yes | checked (read on a whole subtree for Copy and Serialize (Service::require_subtree)) |
| ProcessSimpleAuth | yes | yes | read (Auth service check, distinguished name) |
| ProcessStrongAuth | yes | yes | checked (credentialsExpired, verifierExpired past-only, reply verifier) |
| PromoteLock | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| PropagateSubtreeChanges | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| PurgeAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| put_attributes | yes | yes | checked (the attribute sequence) |
| put_contents | yes | yes | checked (content in segments, text LF to CR, last byte flag; symbolic link null (not copied)) |
| put_last_attribute_sequence | yes | yes | checked (List: each file in a next segment, empty last; depth, direction, ordering; unreadable subdirectories passed over (tests a_deep_list_gives_each_folder_then_its_contents_walking_each_level_in_the_scopes_direction, a_list_of_depth_zero_gives_nothing_and_a_count_of_zero_sets_no_limit); count overrun at depth>1 not copied) |
| put_last_segment | yes | yes | checked (List: each file in a next segment, empty last; depth, direction, ordering; unreadable subdirectories passed over (tests a_deep_list_gives_each_folder_then_its_contents_walking_each_level_in_the_scopes_direction, a_list_of_depth_zero_gives_nothing_and_a_count_of_zero_sets_no_limit); count overrun at depth>1 not copied) |
| put_mark_stack_bottom | yes |  | n/a (memory allocator and garbage collector) |
| put_null_contents | yes | yes | checked (empty last segment, TRUE) |
| put_number_of_children | yes | yes | checked (CARDINAL after the content) |
| put_segment | yes | yes | checked (List: each file in a next segment, empty last; depth, direction, ordering; unreadable subdirectories passed over (tests a_deep_list_gives_each_folder_then_its_contents_walking_each_level_in_the_scopes_direction, a_list_of_depth_zero_gives_nothing_and_a_count_of_zero_sets_no_limit); count overrun at depth>1 not copied) |
| put_version_in_handle | yes | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| raise | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| read_filter | yes | yes | checked (filters (filing::attributes::Filter, leaf, matches; tests in attributes.rs); filter none TRUE not copied) |
| ReadAccelFile | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| ReadAttributeFile | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ReadAttributeFilei | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ReadAttrPrtDebugInfo | yes | yes | n/a (debug and console printing) |
| ReadEntry | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| real_text_file_p | yes | yes | n/a (not called) |
| reclaim | yes |  | n/a (memory allocator and garbage collector) |
| RecordChildPid | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| RecordMainServerPid | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| RecordPid | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| recursive_enumeration | yes | yes | checked (List: each file in a next segment, empty last; depth, direction, ordering; unreadable subdirectories passed over (tests a_deep_list_gives_each_folder_then_its_contents_walking_each_level_in_the_scopes_direction, a_list_of_depth_zero_gives_nothing_and_a_count_of_zero_sets_no_limit); count overrun at depth>1 not copied) |
| register_file | yes | yes | n/a (not called or log plumbing) |
| RejectErrorToString |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| release | yes | yes | n/a (not called or log plumbing) |
| release_context_locks | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| ReleaseAllContextsLocks | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| ReleaseExclusiveImplicitLock | yes | yes | checked (implicit locks per call, fileInUse (Service::implicit; tests another_sessions_exclusive_lock_stops_reading_and_its_share_lock_stops_changing, serialize_checks_read_on_the_tree_before_its_sink_takes_a_null_one_and_stops_at_a_locked_file)) |
| ReleaseExclusiveLock | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| ReleaseSharedImplicitLock | yes | yes | checked (implicit locks per call, fileInUse (Service::implicit; tests another_sessions_exclusive_lock_stops_reading_and_its_share_lock_stops_changing, serialize_checks_read_on_the_tree_before_its_sink_takes_a_null_one_and_stops_at_a_locked_file)) |
| ReleaseSharedLock | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| remote_address | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| RemoveAttributeFromSequence | yes | yes | n/a (attribute sequence and status helpers) |
| RemoveEntry | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| RemoveNullAttributesFromSequence | yes | yes | n/a (attribute sequence and status helpers) |
| RenameHandles | yes | yes | read (handles follow a moved or renamed file (Service::moved)) |
| reset_continuance_timer | yes | yes | checked (3000 s idle ends the server process and its sessions; Continue 600 s) |
| ResetFIDInconsistent | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ResetLogAndFree | yes | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| restore_context | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| restore_current_context | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| ReturnAccessError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnArgumentError | yes | yes | n/a (not called) |
| ReturnAttributeTypeError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnAttributeValueError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnAuthenticationError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnConnectionError | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| ReturnControlTypeError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnControlValueError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnHandleError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnInsertionError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnNoSuchProcedureValueError | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| ReturnRangeError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnScopeTypeError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnScopeValueError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnServiceError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnSessionError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnSpaceError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnTransferError | yes | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnUndefinedError | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| RPC_End_CleanUp | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| RPC_Start | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| rpc_Timeout | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| save_regs_in_stack | yes |  | n/a (memory allocator and garbage collector) |
| SaveAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| SaveExtAttributes | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| SaveFsSharedMemID | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| Search_For_Member |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| SegViolationSignalHandler | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| send_attributes | yes | yes | checked (List: each file in a next segment, empty last; depth, direction, ordering; unreadable subdirectories passed over (tests a_deep_list_gives_each_folder_then_its_contents_walking_each_level_in_the_scopes_direction, a_list_of_depth_zero_gives_nothing_and_a_count_of_zero_sets_no_limit); count overrun at depth>1 not copied) |
| serialize_file | yes | yes | checked (attributes, content (dir: .XNSDirContent or null), children count; read marked) |
| server_Filing4_ChangeAttributes | yes |  | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| server_Filing4_ChangeControls | yes |  | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| server_Filing4_Close | yes |  | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| server_Filing4_Continue | yes |  | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| server_Filing4_Copy | yes |  | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| server_Filing4_Create | yes |  | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| server_Filing4_Delete | yes |  | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| server_Filing4_Deserialize | yes |  | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| server_Filing4_establish_another | yes | yes | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| server_Filing4_Find | yes |  | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| server_Filing4_GetAttributes | yes |  | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| server_Filing4_GetControls | yes |  | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| server_Filing4_List | yes |  | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| server_Filing4_Logoff | yes |  | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| server_Filing4_Logon | yes |  | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| server_Filing4_Move | yes |  | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| server_Filing4_Open | yes |  | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| server_Filing4_Replace | yes |  | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| server_Filing4_ReplaceBytes | yes |  | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| server_Filing4_Retrieve | yes |  | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| server_Filing4_RetrieveBytes | yes |  | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| server_Filing4_Serialize | yes |  | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| server_Filing4_Store | yes |  | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| server_Filing4_UnifyAccessLists | yes |  | n/a (Courier server stubs and dispatch (Drongo: xns::courier, filing::serve)) |
| ServerExit | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| ServerStart | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| set_access_to_defaulted | yes | yes | checked (defaulted lists shown expanded and marked (test a_file_access_list_decides_and_one_without_takes_its_directorys_default, unifying_access_lists_marks_each_file_that_had_its_own_as_modified)) |
| Set_CHS_Address | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| set_continuance_timer | yes | yes | checked (3000 s idle ends the server process and its sessions; Continue 600 s) |
| set_des_key_block | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| set_des_password | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| set_filedate_from_xns | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| set_key | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| Set_String_To_Lowercase | yes | yes | n/a (C library and string helpers) |
| SetAccessType | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| SetExclusiveImplicitLock | yes | yes | checked (implicit locks per call, fileInUse (Service::implicit; tests another_sessions_exclusive_lock_stops_reading_and_its_share_lock_stops_changing, serialize_checks_read_on_the_tree_before_its_sink_takes_a_null_one_and_stops_at_a_locked_file)) |
| SetExclusiveLock | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| SetFIDInconsistent | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| SetFileModeBit | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| SetGroupExecBit | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| SetNodeLimit | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| SetNodePath | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| SetNodeSize | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| SetSharedImplicitLock | yes | yes | checked (implicit locks per call, fileInUse (Service::implicit; tests another_sessions_exclusive_lock_stops_reading_and_its_share_lock_stops_changing, serialize_checks_read_on_the_tree_before_its_sink_takes_a_null_one_and_stops_at_a_locked_file)) |
| SetSharedLock | yes | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| SetSizeLimit | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| SetWorldExecBit | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| setxnsuent | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ShiftAttrSeq | yes | yes | n/a (attribute sequence and status helpers) |
| ShowHostAddress | yes | yes | n/a (debug and console printing) |
| ShowService | yes | yes | n/a (debug and console printing) |
| SigChildSignalHandler | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| simple_directory_recursion | yes | yes | checked (UnifyAccessLists, Move and ChangeAttributes over a subtree (test unifying_access_lists_marks_each_file_that_had_its_own_as_modified)) |
| SortAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| start | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| StopServiceSignalHandler_Child | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| StopServiceSignalHandler_MainServer | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| StoreAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| str_to_bin | yes | yes | n/a (C library and string helpers) |
| strcmpci | yes | yes | n/a (C library and string helpers) |
| string_to_property | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| StringFromName | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| StringToAttr | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| StringToItem | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| stringtotype | yes | yes | n/a (C library and string helpers) |
| strinsert | yes | yes | n/a (C library and string helpers) |
| StripUnixPath | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| strong_key_does_not_exists | yes | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| strtolower | yes | yes | n/a (C library and string helpers) |
| strtoupper | yes | yes | n/a (C library and string helpers) |
| SubtractRootSizes | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| SubtreeSizeUtility | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| sufficient_hb | yes |  | n/a (memory allocator and garbage collector) |
| SuspiciousXnsNameInEntry | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| TableEntryFilename | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| TempAttrToOrdering | yes | yes | read (Serialize normalises ordering and user-name attributes before writing (GetSerAttributes); not traced to values) |
| termset | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| TheOnlyPid | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| TimeStampCurrentContext | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| tl_mark | yes |  | n/a (memory allocator and garbage collector) |
| tl_mark_all | yes |  | n/a (memory allocator and garbage collector) |
| to_external_handle | yes | yes | checked (handles: invalid HandleError [invalid], null where disallowed [nullDisallowed] (Service::handle)) |
| toascii | yes |  | n/a (C library and string helpers) |
| ToLower |  | yes | n/a (C library and string helpers) |
| TPN_equal |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| TraverseSTTree | yes | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| typetostring | yes | yes | n/a (C library and string helpers) |
| unix_raise | yes | yes | checked (host errno to Filing error (test a_host_error_becomes_the_filing_error_sds_raises_for_it)) |
| unix_to_xnstime | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| UnixToXnsName | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| UnixToXnsPathname | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| unlock_allocation_table | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| unlock_context | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| unlock_context_and_allocation | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| unlock_current_context | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| unlock_father | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| unlock_file_locks | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| UnMaskPosition | yes | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| UnprefixSpecialChars |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| UnsetFileModeBit | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| UnsetGroupExecBit | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| UnsetWorldExecBit | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| UpdateAccessFromEntry | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| UpdateAttributeFile | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| UpdateContextAccessRights | yes | yes | checked (a handle's access control limits its rights (Service::effective; test a_handle_opened_for_reading_only_may_not_write_and_gets_its_controls_back_one_by_one)) |
| UpdateEntryInAccelTable | yes | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| UpdateEntryPosition | yes | yes | read (children kept in name, date or position order; Drongo orders each listing by the directory's ordering (test a_scope_ordering_orders_each_directory_and_a_descending_one_walks_it_backward)) |
| UpdateMembershipCache | yes | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| UpdateUnixPathForFileID | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| uppercase | yes | yes | n/a (C library and string helpers) |
| uppercasen | yes | yes | n/a (C library and string helpers) |
| user_prompt | yes | yes | n/a (debug and console printing) |
| UserMatches | yes | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| UserToAttr | yes | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| verifier_from_context | yes | yes | checked (strong verifier kept per session, never refused after Logon (test a_session_is_known_by_its_token_whatever_verifier_comes_with_it)) |
| verifier_to_context | yes | yes | checked (strong verifier kept per session, never refused after Logon (test a_session_is_known_by_its_token_whatever_verifier_comes_with_it)) |
| VerifyLicence |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| WeLockedContext | yes | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| WriteAttribute | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| xns_ctime | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| xns_to_unixtime | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| XNSCatFF00 | yes | yes | n/a (C library and string helpers) |
| XnsToUnixPathname | yes | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| XOR_64_Bit |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| xor_block | yes |  | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |

## fileservice-fsadm5: File Service administration (SDS 14 fsadm5; SDS 12 fsadmin5 is stripped) (943/1008)

Drongo: src/exec/fs.rs, src/volumes.rs

| Function | SDS 12 | SDS 14 | Status |
|---|---|---|---|
| AccelFileName |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| AccessListToAttr |  | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AccessListToAttr4 |  | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AccessListToAttr5 |  | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AccessRightsIndeterminate |  | yes | n/a (turns Filing, Authentication and Clearinghouse errors into texts: fsadm5 works as a Filing client of its own server; Drongo's Executive changes its store directly) |
| AccessRightsInsufficient |  | yes | n/a (turns Filing, Authentication and Clearinghouse errors into texts: fsadm5 works as a Filing client of its own server; Drongo's Executive changes its store directly) |
| AcquireExclusiveImplicitLock |  | yes | checked (implicit locks per call, fileInUse (Service::implicit; tests another_sessions_exclusive_lock_stops_reading_and_its_share_lock_stops_changing, serialize_checks_read_on_the_tree_before_its_sink_takes_a_null_one_and_stops_at_a_locked_file)) |
| AcquireSharedImplicitLock |  | yes | checked (implicit locks per call, fileInUse (Service::implicit; tests another_sessions_exclusive_lock_stops_reading_and_its_share_lock_stops_changing, serialize_checks_read_on_the_tree_before_its_sink_takes_a_null_one_and_stops_at_a_locked_file)) |
| add_attr_seq_in_sequence |  | yes | n/a (attribute sequence and status helpers) |
| Add_DBS_SecondaryProperty |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| AddAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| AddAccessEntry |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| AddAllExtAttributes |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| AddAttrInSequence |  | yes | n/a (attribute sequence and status helpers) |
| addAttrSeqInPreallocSequence |  | yes | n/a (attribute sequence and status helpers) |
| AddDesktopInSequence |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| AddEntryChangeAttr |  | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddEntryCopy |  | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddEntryCreate |  | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddEntryDelete |  | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddEntryDeserialize |  | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddEntryInAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| AddEntryInTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| AddEntryInternal |  | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddEntryMove |  | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddEntryRename |  | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddEntryStore |  | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| AddFileDrawerInSequence |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| AddFileInAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| AddGroupPropertyID |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| AddMember |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| AddName |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| AddRandomDiscrAttribute |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| AddVolumeInSequence |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| alloc_context |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| alloc_file_handle |  | yes | checked (handles: invalid HandleError [invalid], null where disallowed [nullDisallowed] (Service::handle)) |
| alloc_file_handle0 |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| alloc_internal_file_handle |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| Allocate |  | yes | n/a (memory allocator and garbage collector) |
| Allocate_Sequence_of_Unspecified |  | yes | n/a (memory allocator and garbage collector) |
| AllocateSTNode |  | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| ASCIItoInteger |  | yes | n/a (C library and string helpers) |
| AssemblePermissionString |  | yes | checked (List File Drawers: owner, size, access list with permissions (test a_file_drawer_is_added_with_an_access_list_and_listed_as_the_guide_shows)) |
| AssignNewPositionsForDir |  | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| AssignNewPositionsForTable |  | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| ATH_BUILD_KEY |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| ATH_DECRYPT_CBCC |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| ATH_ENCRYPT_CBCC |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| ATH_ENCRYPT_ECB |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| ATH_SET_ODD_PARITY |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| atoib |  | yes | n/a (C library and string helpers) |
| AttachContextArea |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| AttrDirAccess |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| AttrDirExists |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| AttrDirName |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| AttrFileAccess |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| AttrFileName |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| attribute_file_p |  | yes | n/a (SDS attribute files; Drongo keeps attributes in .xns-attributes, hidden as clutter) |
| attribute_here |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| AttributeFileDate |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| AttrInAccelFile |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| AttrToAccessList |  | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToAccessList4 |  | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToAccessList5 |  | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToBoolean |  | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToCardinal |  | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToCHNameString |  | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToFileID |  | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToLongCardinal |  | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToOrdering |  | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToPosition |  | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToString |  | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrToUser |  | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| AttrTypeInSequence |  | yes | n/a (attribute sequence and status helpers) |
| Authentication2_ChangeSimpleKey |  | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| Authentication2_ChangeStrongKey |  | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| Authentication2_CheckSimpleCredentials |  | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| Authentication2_CreateSimpleKey |  | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| Authentication2_CreateStrongKey |  | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| Authentication2_DeleteSimpleKey |  | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| Authentication2_DeleteStrongKey |  | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| Authentication2_GetStrongCredentials |  | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| BackoutChanges |  | yes | checked (a failed Store or Deserialize leaves nothing (test a_store_larger_than_memory_bulk_data_goes_to_disk_whole_and_an_abandoned_one_leaves_nothing)) |
| bd_check |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| bdt_error |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| bdt_sink_servers |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| bdt_source_group_propid |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| bdt_termination_procedure |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| BooleanToAttr |  | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| BroadcastForServers |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| BuildAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| BuildSTTree |  | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| BusErrorSignalHandler |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| Bytes_Copy |  | yes | n/a (C library and string helpers) |
| Cache_Online_CHS_Addresses |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Cache_Sink_Doms |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Cache_Sink_Members |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Cache_Sink_Objects |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Cache_Sink_Orgs |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Caching_CHSMembers |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Caching_Domains |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Caching_Members |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Caching_Objects |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Caching_Organizations |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Caching_Servers |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Caching_Services |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| cancel_continuance_timer |  | yes | checked (3000 s idle ends the server process and its sessions; Continue 600 s) |
| CardinalToAttr |  | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| ch_name_from_strings |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| CH_NameToString |  | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| CH_StringToName |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| ChangeAdministratorPrivileges |  | yes | n/a (marks the Filing session it opens as the administrator's (context area, privileges, time); Drongo's Executive needs no session of its own) |
| ChangeAttribute |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ChangeAttributesInAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| ChangeAttrInSequence |  | yes | n/a (attribute sequence and status helpers) |
| ChangeEntry |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| ChangeExtAttribute |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ChangeFileDrawer |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| ChangeLock |  | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| ChangeMultiAttributes |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ChangeMultiExtAttributes |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ChangeOrderingFieldInAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| ChangeValue |  | yes | n/a (not called or log plumbing) |
| ChangeVolumeName |  | yes | checked (Change Volume and Delete Volume (off-line volume, emptied, confirmed); Drongo as SDS (test a_volume_is_renamed_when_offline_and_deleted_once_confirmed)) |
| ChangeVolumeState |  | yes | checked (volume state on-line/off-line; Drongo as SDS (test a_volume_taken_offline_serves_no_drawers_until_online_again)) |
| CharTranslation_Iso_To_Xerox |  | yes | n/a (ISO 8859-1 / Xerox character set tables read from iso_xerox.tbl and xerox_iso.tbl for the terminal; Drongo converts with its own tables (xns charset)) |
| CharTranslation_Xerox_To_Iso |  | yes | n/a (ISO 8859-1 / Xerox character set tables read from iso_xerox.tbl and xerox_iso.tbl for the terminal; Drongo converts with its own tables (xns charset)) |
| check_child_process_global_data |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| check_configuration_file |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| check_configuration_file_time |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| Check_deb_out |  | yes | n/a (UNIX process and environment handling (daemons, signals, tty, environment, message catalog, trace output)) |
| check_not_failure |  | yes | n/a (attribute sequence and status helpers) |
| check_session |  | yes | checked (token only, verifier not checked; 3000 s idle (set_continuance_timer)) |
| CheckAccelTableAttrs |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| CheckAccessControl |  | yes | checked (a handle's access control limits its rights (Service::effective; test a_handle_opened_for_reading_only_may_not_write_and_gets_its_controls_back_one_by_one)) |
| CheckAccessList |  | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| CheckAccessListAliases |  | yes | n/a (not called (aliases resolved by IsMemberOfGroup)) |
| CheckAccessListGroups |  | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| CheckAccessListNames |  | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| CheckAccessRights |  | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| CheckAccessRightsToSubtree |  | yes | checked (read on a whole subtree for Copy and Serialize (Service::require_subtree)) |
| checkAllChildrenPids |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| CheckAndDeleteAttrFiles |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| CheckAttribute |  | yes | checked (no value: AttributeValueError [disallowed, type]) |
| CheckChildrenPids |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| CheckEffectiveAccess |  | yes | checked (a handle's access control limits its rights (Service::effective; test a_handle_opened_for_reading_only_may_not_write_and_gets_its_controls_back_one_by_one)) |
| CheckEntryPosition |  | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| CheckFIDtableEntry |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| CheckFileSizeConsistency |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| CheckForEmptyVolume |  | yes | checked (Change Volume and Delete Volume (off-line volume, emptied, confirmed); Drongo as SDS (test a_volume_is_renamed_when_offline_and_deleted_once_confirmed)) |
| CheckFsSharedMemID |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| CheckGracePeriod |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| CheckMainServersPids |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| CheckMembershipCache |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| CheckoutLicense |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| CheckPids |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| CheckPointAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| CheckPositionsInDir |  | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| CheckScavenge |  | yes | read (Scavenge Volume and its log: rebuilds the fid table and attribute files of the UNIX store; Drongo scavenges its own store (volumes::scavenge, test scavenge_puts_a_damaged_volume_right_and_its_log_names_each_problem)) |
| CheckSimpleCredsWithAuthServer |  | yes | read (simple credentials checked with the Authentication Service, distinguished name from the Clearinghouse; Drongo checks in-process (ProcessSimpleAuth)) |
| CheckUnixAccessRights |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| CheckVolumeRegistration |  | yes | read (registers the volume (and the server) in the Clearinghouse; Drongo registers volumes with their service (refresh_services)) |
| CheckWildcardValidity |  | yes | checked (owner and access-list names: in the Clearinghouse (distinguished name), wildcard parts whole and ordered, named domain must exist (test owners_and_access_list_names_are_checked_in_the_clearinghouse_as_fsadm5_does)) |
| CheckXNSAccessRights |  | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| ChekAccelFileAttrSeq |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| childProcessTermination |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| CHServers_To_Address |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| CleanChildPid |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| CleanInternalHandles |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| CleanMainServerPid |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| CleanPid |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| Clear_Bytes |  | yes | n/a (C library and string helpers) |
| ClearAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| ClearChNameList |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| ClearDirTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| Clearinghouse3_AddGroupProperty |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_AddItemProperty |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_AddMember |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_AddSelf |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ChangeItem |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_CreateAlias |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_CreateObject |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_DeleteAlias |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_DeleteMember |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_DeleteObject |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_DeleteProperty |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_DeleteSelf |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_IsMember |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListAliases |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListAliasesOf |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListDomains |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListDomainsServed |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListObjects |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListOrganizations |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_ListProperties |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_LookupObject |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_RetrieveAddresses |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_RetrieveItem |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse3_RetrieveMembers |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| ClearinghouseNameDefault |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| CloseAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| CloseFIDtable |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| CloseFileHandle |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| CloseFilingSession |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| cmpFID |  | yes | n/a (C library and string helpers) |
| CmpNsAddr |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| CmpnUnspecified |  | yes | n/a (C library and string helpers) |
| CompactFidTable |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| CompactVolFidTable |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| Compare_Lower_String |  | yes | n/a (C library and string helpers) |
| Compare_NSAddresses |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Compare_Server_With_Service |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Compare_Upper_String |  | yes | n/a (C library and string helpers) |
| CompareMemberShip |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| ComparePosition |  | yes | read (children kept in name, date or position order; Drongo orders each listing by the directory's ordering (test a_scope_ordering_orders_each_directory_and_a_descending_one_walks_it_backward)) |
| ComparePositionAttributes |  | yes | read (children kept in name, date or position order; Drongo orders each listing by the directory's ordering (test a_scope_ordering_orders_each_directory_and_a_descending_one_walks_it_backward)) |
| CompleteAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| CompNameInAttrSequences |  | yes | n/a (attribute sequence and status helpers) |
| CompStringAttributesCaseI |  | yes | n/a (attribute sequence and status helpers) |
| compute_checksum |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ComputeGMTOffset |  | yes | n/a (string, number and time helpers) |
| ComputePosition |  | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| ConnectToNextCHS |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| ConnectToNextCHServers |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| console_message |  | yes | n/a (debug and console printing) |
| continuance_expiration |  | yes | checked (3000 s idle ends the server process and its sessions; Continue 600 s) |
| ConvAccessListToExt |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| ConvAccessListToInt |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| convert_access_entry_4to5 |  | yes | checked (Filing 4 access set word) |
| convert_access_entry_5to4 |  | yes | checked (Filing 4 access set word) |
| Convert_ASCII_TO_XCC |  | yes | n/a (password hashing helper) |
| convert_attribute_access_4to5 |  | yes | checked (Filing 4 access sets and page sizes (test a_filing_4_client_gets_access_sets_and_sizes_in_pages)) |
| convert_attribute_access_5to4 |  | yes | checked (Filing 4 access sets and page sizes (test a_filing_4_client_gets_access_sets_and_sizes_in_pages)) |
| convert_attribute_size_4to5 |  | yes | checked (pages) |
| convert_attribute_size_5to4 |  | yes | checked (pages, rounded up) |
| convert_attributes_4to5 |  | yes | checked (Filing 4 access sets and page sizes (test a_filing_4_client_gets_access_sets_and_sizes_in_pages)) |
| convert_attributes_5to4 |  | yes | checked (Filing 4 access sets and page sizes (test a_filing_4_client_gets_access_sets_and_sizes_in_pages)) |
| Convert_String_Pas_To_Blocks |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| ConvertTime |  | yes | n/a (string, number and time helpers) |
| copy_string |  | yes | n/a (C library and string helpers) |
| CopyAttribute |  | yes | n/a (attribute sequence and status helpers) |
| CopyKnownAccessTypes |  | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| CountEntries |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| cour_addr_req |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_bdt_finish |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_bdt_fork |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_begin_passthru |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_begin_passthru_when_idle |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_client_request |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_close_conn |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_close_other_conns |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_del_value |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_end_passthru |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_enter_service |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_establish_conn |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_establish_service |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_get_ret |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_get_value |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_handoff_fork |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_open_fd |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_poll_service |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_quit_service |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_raise |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_raise_system_error |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_register_helper |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_rem_addr_req |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_reset_uid |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Cour_Retrieve_Item |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_retrieve_item |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_send_call |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_send_call_get_ret |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_send_noproc_return |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_send_return |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_server_countdown |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_set_value |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_special_handoff_fork |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_timer |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| CpynUnspecified |  | yes | n/a (C library and string helpers) |
| CpySessionStruct |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| CrashSignalHandler |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| Create_Strong_Key_From_Pas |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| Create_Strong_Service_Pas |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| CreateClientStrongKey |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| CreateDesktopsDirAttributes |  | yes | checked (Desktops directory made with each volume, *:*:* read/add/remove (volumes::DESKTOPS_RIGHTS)) |
| CreateEmptyAttrFile |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| CreateEmptyOplog |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| CreateFidTable |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| CreateFileDrawer |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| CreateUserGroup |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| CreateVolume |  | yes | read (Create Volume / List Volumes: SDS volumes are local names (at most 40, ASCII, no IsIllegalChar characters); Drongo volumes are Clearinghouse names as on Services (COVERAGE File Service, fsadm5)) |
| CreateVolumeAttributes |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| ctrlcHandler |  | yes | n/a (UNIX process and environment handling (daemons, signals, tty, environment, message catalog, trace output)) |
| Deallocate |  | yes | n/a (memory allocator and garbage collector) |
| DebugAttributeSequence |  | yes | n/a (debug and console printing) |
| decrement_bdt_count |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| DegradeLock |  | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| DelChar |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| DeleteAttrFiles |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| DeleteDesktop |  | yes | checked (List Desktops and Delete Desktop (test desktops_are_listed_and_deleted_and_their_directory_cannot_be)) |
| DeleteEntry |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| DeleteEntryInAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| DeleteEntryInternal |  | yes | checked (Delete: what the caller may write goes, the rest stays (test deleting_a_folder_removes_what_the_caller_may_write_and_keeps_the_rest_with_the_folder)) |
| DeleteExtraAttrFiles |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| DeleteFidTable |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| DeleteFile |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| DeleteFileDrawer |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| DeleteFileID |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| DeleteFileIDFromPath |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| DeleteFileInAccFile |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| DeleteFileTree |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| DeleteMember |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| DeleteObject |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| DeleteOpLog |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| DeletePartiallyCreatedFiles |  | yes | checked (a failed Store or Deserialize leaves nothing (test a_store_larger_than_memory_bulk_data_goes_to_disk_whole_and_an_abandoned_one_leaves_nothing)) |
| DeleteSingleEntry |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| DeleteSubTree |  | yes | checked (Delete: what the caller may write goes, the rest stays (test deleting_a_folder_removes_what_the_caller_may_write_and_keeps_the_rest_with_the_folder)) |
| DeleteTree |  | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| DeleteVolume |  | yes | checked (Change Volume and Delete Volume (off-line volume, emptied, confirmed); Drongo as SDS (test a_volume_is_renamed_when_offline_and_deleted_once_confirmed)) |
| DestroyContextArea |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| DetachChildServer |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| DisplayAccessEntry |  | yes | n/a (debug and console printing) |
| DisplayAccessList |  | yes | n/a (debug and console printing) |
| DisplayAccessType |  | yes | n/a (debug and console printing) |
| DisplayActivity |  | yes | checked (Show Activity: the File Service sessions (test activity_and_statistics_show_the_file_service_connections_and_counts)) |
| DisplayAttribute |  | yes | n/a (debug and console printing) |
| DisplayAttributeFile |  | yes | n/a (debug and console printing) |
| DisplayAttributeInFile |  | yes | n/a (debug and console printing) |
| DisplayAttributeSequence |  | yes | n/a (debug and console printing) |
| displayChoices |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| DisplayDesktopInfo |  | yes | checked (List Desktops and Delete Desktop (test desktops_are_listed_and_deleted_and_their_directory_cannot_be)) |
| DisplayVolumeInfo |  | yes | read (Create Volume / List Volumes: SDS volumes are local names (at most 40, ASCII, no IsIllegalChar characters); Drongo volumes are Clearinghouse names as on Services (COVERAGE File Service, fsadm5)) |
| DomainNameFromString |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| DuplicateAttribute |  | yes | n/a (attribute sequence and status helpers) |
| DuplicateAttrSequence |  | yes | n/a (attribute sequence and status helpers) |
| DuplicatePosition |  | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| EmptyOperationLog |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| EmStopServiceCmd |  | yes | read (Stop Service: stops the UNIX file server process and its volume sessions; Drongo stops the service in-process (Executive Stop Service)) |
| EndRPCCheckPointAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| equal_verifier |  | yes | checked (strong verifier kept per session, never refused after Logon (test a_session_is_known_by_its_token_whatever_verifier_comes_with_it)) |
| ErrorInd |  | yes | n/a (turns Filing, Authentication and Clearinghouse errors into texts: fsadm5 works as a Filing client of its own server; Drongo's Executive changes its store directly) |
| examDefault |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| excmd_service |  | yes | n/a (dispatches the command named on fsadm5's command line ("Invalid %s command"); Drongo's commands are its Executive's) |
| ExistInAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| Expand_DomainName |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Expand_Name |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| ExpandDefaultedAccessListAttr |  | yes | checked (defaulted lists shown expanded and marked (test a_file_access_list_decides_and_one_without_takes_its_directorys_default, unifying_access_lists_marks_each_file_that_had_its_own_as_modified)) |
| ExpandUnixPath |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ExtractAttributeFromSequence |  | yes | n/a (attribute sequence and status helpers) |
| ExtractNames |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| FetchExtAttribute |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| FileDate |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| FileDirName |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| fileExists |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| FileExists |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| FileIDToAttr |  | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| FileInUse |  | yes | n/a (turns Filing, Authentication and Clearinghouse errors into texts: fsadm5 works as a Filing client of its own server; Drongo's Executive changes its store directly) |
| FileNameFromPathname |  | yes | checked (Open by fileID, name and version, pathname (Service::identify, parse_pathname; test open_in_a_directory_needs_a_name_pathname_or_file_id_and_passes_over_other_attributes, a_file_id_opens_its_file_whatever_parent_id_comes_with_it)) |
| FileNotFound |  | yes | n/a (turns Filing, Authentication and Clearinghouse errors into texts: fsadm5 works as a Filing client of its own server; Drongo's Executive changes its store directly) |
| Filing5_ChangeAttributes |  | yes | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_ChangeControls |  | yes | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Close |  | yes | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Continue |  | yes | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Copy |  | yes | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Create |  | yes | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Delete |  | yes | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Deserialize |  | yes | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Find |  | yes | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_GetAttributes |  | yes | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_GetControls |  | yes | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_List |  | yes | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Logoff |  | yes | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Logon |  | yes | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Move |  | yes | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Open |  | yes | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Replace |  | yes | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_ReplaceBytes |  | yes | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Retrieve |  | yes | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_RetrieveBytes |  | yes | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Serialize |  | yes | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_Store |  | yes | n/a (Filing client stubs linked in, not called by the server) |
| Filing5_UnifyAccessLists |  | yes | n/a (Filing client stubs linked in, not called by the server) |
| FillupStrWithChsName |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| FilterAttrSequence |  | yes | n/a (attribute sequence and status helpers) |
| find_address |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Find_CHS_CB_From_NSAddress |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Find_CHServer_CB_From_Name |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Find_Domain_CB |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Find_Organization_CB |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Find_Server_CB_From_Name |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Find_Server_CB_From_NSAddress |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Find_Service_CB_From_Name |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Find_Service_CB_From_NSAddress |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| FindAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| FindAccess |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| FindAccessListName |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| FindEntryInAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| FindName |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| FlushAndClose |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| Free_CHServer_CB |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| free_context |  | yes | read (frees the context's file locks (free_file_locks)) |
| Free_Domain_CB |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| free_file_locks |  | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| Free_Organization_CB |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Free_Server_CB |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Free_Service_CB |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| FreeDesktopInfoSequence |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| FreeExtAttributes |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| FreeFileDrawerInfoSequence |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| FreeIntAccessList |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| freeSessionInfoSequence |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| FreeVolumeInfoSequence |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| from_external_handle |  | yes | checked (handles: invalid HandleError [invalid], null where disallowed [nullDisallowed] (Service::handle)) |
| fs_alloc_stats |  | yes | n/a (memory allocator and garbage collector) |
| FS_internalize_SegmentOfAttributeSequence |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| FS_internalize_StreamOfAttributeSequence |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| fs_stat |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| FSAddFileDrawer |  | yes | checked (new drawer name: at most 100, IsIllegalChar # : ; < ' > [ * ] , refused with "Illegal character." and asked again; Drongo refuses / and \ too (test a_new_drawer_name_with_an_illegal_character_is_asked_again)) |
| FsAdminSessionttyName |  | yes | n/a (UNIX process and environment handling (daemons, signals, tty, environment, message catalog, trace output)) |
| FSChangeFileDrawer |  | yes | checked (owner and access-list names: in the Clearinghouse (distinguished name), wildcard parts whole and ordered, named domain must exist (test owners_and_access_list_names_are_checked_in_the_clearinghouse_as_fsadm5_does)) |
| FSChangeProfile |  | yes | read (File Service profile (Show/Change Profile): SDS keeps its own profile file; Drongo follows the Services profile) |
| FSChangeVolume |  | yes | checked (Change Volume and Delete Volume (off-line volume, emptied, confirmed); Drongo as SDS (test a_volume_is_renamed_when_offline_and_deleted_once_confirmed)) |
| FSCreateVolume |  | yes | read (Create Volume / List Volumes: SDS volumes are local names (at most 40, ASCII, no IsIllegalChar characters); Drongo volumes are Clearinghouse names as on Services (COVERAGE File Service, fsadm5)) |
| FSDeleteDesktop |  | yes | checked (List Desktops and Delete Desktop (test desktops_are_listed_and_deleted_and_their_directory_cannot_be)) |
| FSDeleteFileDrawer |  | yes | checked (Delete File Drawer: Desktops refused, Delete <name>?, not empty asked again; as Drongo (test desktops_are_listed_and_deleted_and_their_directory_cannot_be)) |
| FSDeleteVolume |  | yes | checked (Change Volume and Delete Volume (off-line volume, emptied, confirmed); Drongo as SDS (test a_volume_is_renamed_when_offline_and_deleted_once_confirmed)) |
| FSListDesktops |  | yes | checked (List Desktops and Delete Desktop (test desktops_are_listed_and_deleted_and_their_directory_cannot_be)) |
| FSListFileDrawers |  | yes | checked (List File Drawers: owner, size, access list with permissions (test a_file_drawer_is_added_with_an_access_list_and_listed_as_the_guide_shows)) |
| FSListVolumes |  | yes | read (Create Volume / List Volumes: SDS volumes are local names (at most 40, ASCII, no IsIllegalChar characters); Drongo volumes are Clearinghouse names as on Services (COVERAGE File Service, fsadm5)) |
| FSOfflineVolume |  | yes | checked (volume state on-line/off-line; Drongo as SDS (test a_volume_taken_offline_serves_no_drawers_until_online_again)) |
| FSOnlineVolume |  | yes | checked (volume state on-line/off-line; Drongo as SDS (test a_volume_taken_offline_serves_no_drawers_until_online_again)) |
| FSResetScavengerLog |  | yes | read (Scavenge Volume and its log: rebuilds the fid table and attribute files of the UNIX store; Drongo scavenges its own store (volumes::scavenge, test scavenge_puts_a_damaged_volume_right_and_its_log_names_each_problem)) |
| FSScavengeVolume |  | yes | read (Scavenge Volume and its log: rebuilds the fid table and attribute files of the UNIX store; Drongo scavenges its own store (volumes::scavenge, test scavenge_puts_a_damaged_volume_right_and_its_log_names_each_problem)) |
| FSShowActivity |  | yes | checked (Show Activity: the File Service sessions (test activity_and_statistics_show_the_file_service_connections_and_counts)) |
| FSShowProfile |  | yes | read (File Service profile (Show/Change Profile): SDS keeps its own profile file; Drongo follows the Services profile) |
| FSShowScavengerLog |  | yes | read (Scavenge Volume and its log: rebuilds the fid table and attribute files of the UNIX store; Drongo scavenges its own store (volumes::scavenge, test scavenge_puts_a_damaged_volume_right_and_its_log_names_each_problem)) |
| FSStopService |  | yes | read (Stop Service: stops the UNIX file server process and its volume sessions; Drongo stops the service in-process (Executive Stop Service)) |
| garbage_collect_contexts |  | yes | n/a (memory allocator and garbage collector) |
| GarbageCollectEntry |  | yes | n/a (membership cache upkeep) |
| get_auth_err_msg |  | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| get_auth_pblm_msg |  | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| Get_CHS_Members |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| get_data_filename |  | yes | checked (directory content in .XNSDirContent (Drongo .xns-content)) |
| get_directory_name |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| get_home_address |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| get_is_directory |  | yes | checked (numberOfChildren, isDirectory, parentID, ordering attributes (Service::attribute)) |
| get_max_filename_length |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| get_name |  | yes | checked (Open by fileID, name and version, pathname (Service::identify, parse_pathname; test open_in_a_directory_needs_a_name_pathname_or_file_id_and_passes_over_other_attributes, a_file_id_opens_its_file_whatever_parent_id_comes_with_it)) |
| get_o_veri |  | yes | n/a (UNIX process and environment handling (daemons, signals, tty, environment, message catalog, trace output)) |
| get_service_root |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| get_tty |  | yes | n/a (debug and console printing) |
| get_unix_pathname |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| get_version |  | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| Get_XNS_User |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| GetAccessType |  | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| GetAllAttributes |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetAllExtAttributes |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetAllUnixFileAttributes |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetAttrFileSize |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetAttribute |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetAttributeSequences |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| GetAttributesInAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| GetAttrInSequence |  | yes | n/a (attribute sequence and status helpers) |
| GetAttrInSequence0 |  | yes | n/a (attribute sequence and status helpers) |
| GetAttrInSequence1 |  | yes | n/a (attribute sequence and status helpers) |
| GetCachedFilingSession |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| GetCalsType |  | yes | checked (text LF to CR on the way out; host file type from its first bytes (tests a_host_text_file_is_retrieved_with_line_feeds_as_carriage_returns_and_a_stored_one_as_stored, a_host_file_is_typed_by_its_first_bytes_and_made_by_nobody_in_particular)) |
| GetChildrenCount |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| GetChoice |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| GetCHSAddress |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| GetContextAccessRights |  | yes | checked (a handle's access control limits its rights (Service::effective; test a_handle_opened_for_reading_only_may_not_write_and_gets_its_controls_back_one_by_one)) |
| getCurrentLoggedInUserName |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| getCurrentLoggedInUserPasswd |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| GetCurrentUser |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetDataFile |  | yes | checked (directory content file) |
| GetDecimal |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| GetDirectoryTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| GetDistNameStr |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| GetDistNameStr_SmsStub |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| GetDrawerName |  | yes | checked (new drawer name: at most 100, IsIllegalChar # : ; < ' > [ * ] , refused with "Illegal character." and asked again; Drongo refuses / and \ too (test a_new_drawer_name_with_an_illegal_character_is_asked_again)) |
| GetDummyVolInfo |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| GetEmptyAttributeSequence |  | yes | n/a (attribute sequence and status helpers) |
| GetEntryPosition |  | yes | read (children kept in name, date or position order; Drongo orders each listing by the directory's ordering (test a_scope_ordering_orders_each_directory_and_a_descending_one_walks_it_backward)) |
| GetExplicitAccessList |  | yes | checked (defaulted lists shown expanded and marked (test a_file_access_list_decides_and_one_without_takes_its_directorys_default, unifying_access_lists_marks_each_file_that_had_its_own_as_modified)) |
| GetExtAttribute |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetFIDkeyFromUnixPath |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetFileIDFromUnixPath |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetFileIDFromUnixPathInternal |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetFileRandomDiscr |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetFirstPosition |  | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| GetFsSharedMemID |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| GetGlobalChildrenCount |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| GetHashKey |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| GetHomeAddress |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| GetID |  | yes | n/a (not called or log plumbing) |
| GetLastModifiedTime |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetLastPosition |  | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| getLength |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| GetLimitFromNode |  | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| GetMainServersCount |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| GetMidPosition |  | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| GetMultiAttributes |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetMultiExtAttributes |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetMultiUnixFileAttributes |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetNameVersion |  | yes | checked (Open by fileID, name and version, pathname (Service::identify, parse_pathname; test open_in_a_directory_needs_a_name_pathname_or_file_id_and_passes_over_other_attributes, a_file_id_opens_its_file_whatever_parent_id_comes_with_it)) |
| GetNbOfSharedLocks |  | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| GetNbOfSubFilesUsed |  | yes | checked (other sessions' handles on a file or under it: fileInUse (Service::in_use)) |
| GetNbOfUses |  | yes | checked (other sessions' handles on a file or under it: fileInUse (Service::in_use)) |
| GetNetworkAddress |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| GetNewVolumeName |  | yes | read (Create Volume / List Volumes: SDS volumes are local names (at most 40, ASCII, no IsIllegalChar characters); Drongo volumes are Clearinghouse names as on Services (COVERAGE File Service, fsadm5)) |
| GetNumberOfChildren |  | yes | checked (numberOfChildren, isDirectory, parentID, ordering attributes (Service::attribute)) |
| GetNumberOfVolumeSessions |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| GetOperationLogSize |  | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| GetOrderingAttr |  | yes | checked (numberOfChildren, isDirectory, parentID, ordering attributes (Service::attribute)) |
| GetOrderingType |  | yes | checked (numberOfChildren, isDirectory, parentID, ordering attributes (Service::attribute)) |
| GetParent |  | yes | checked (numberOfChildren, isDirectory, parentID, ordering attributes (Service::attribute)) |
| GetParentName |  | yes | checked (numberOfChildren, isDirectory, parentID, ordering attributes (Service::attribute)) |
| GetPathFromNode |  | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| GetPidsCount |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| GetPositionInAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| GetScavengeStatus |  | yes | read (Scavenge Volume and its log: rebuilds the fid table and attribute files of the UNIX store; Drongo scavenges its own store (volumes::scavenge, test scavenge_puts_a_damaged_volume_right_and_its_log_names_each_problem)) |
| GetSizeFromNode |  | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| GetSizeLimit |  | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| GetStoredSize |  | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| GetSubtreeSizeFromAttr |  | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| GetSubtreeSizeFromFile |  | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| GetText |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| GetTmpDbmPath |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| GetUnixErrMsg |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetUnixFile_type |  | yes | checked (text LF to CR on the way out; host file type from its first bytes (tests a_host_text_file_is_retrieved_with_line_feeds_as_carriage_returns_and_a_stored_one_as_stored, a_host_file_is_typed_by_its_first_bytes_and_made_by_nobody_in_particular)) |
| GetUnixFileAttribute |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetUnixPathFromFileID |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetValidChsName |  | yes | checked (owner and access-list names: in the Clearinghouse (distinguished name), wildcard parts whole and ordered, named domain must exist (test owners_and_access_list_names_are_checked_in_the_clearinghouse_as_fsadm5_does)) |
| GetVolumeAttributes |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| GetVolumeName |  | yes | read (Create Volume / List Volumes: SDS volumes are local names (at most 40, ASCII, no IsIllegalChar characters); Drongo volumes are Clearinghouse names as on Services (COVERAGE File Service, fsadm5)) |
| GetVolumePath |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| getXNSuser |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| GetYesNo |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| grab_context |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| Hash_Pas |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| hashpass |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |
| hex_val |  | yes | n/a (C library and string helpers) |
| iGetNbOfSharedLocks |  | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| iGetNbOfSubFilesUsed |  | yes | checked (other sessions' handles on a file or under it: fileInUse (Service::in_use)) |
| iGetNbOfUses |  | yes | checked (other sessions' handles on a file or under it: fileInUse (Service::in_use)) |
| iIsExclusivelyLocked |  | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| increment_bdt_count_and_fork |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Init_CHServers |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| init_context |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| init_context_area |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| Init_Domains |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| init_file_handle |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| init_multi_calls |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Init_Organizations |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Init_Servers |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Init_Services |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| InitAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| InitAccess |  | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| InitContextLockFlags |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| InitializeProfileData |  | yes | read (File Service profile (Show/Change Profile): SDS keeps its own profile file; Drongo follows the Services profile) |
| InitializeScavLog |  | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| InitilizeOpLog |  | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| InitPidsArray |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| InsertEntryAfter |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| InsertEntryBefore |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| InsertEntryByDate |  | yes | read (children kept in name, date or position order; Drongo orders each listing by the directory's ordering (test a_scope_ordering_orders_each_directory_and_a_descending_one_walks_it_backward)) |
| InsertEntryByName |  | yes | read (children kept in name, date or position order; Drongo orders each listing by the directory's ordering (test a_scope_ordering_orders_each_directory_and_a_descending_one_walks_it_backward)) |
| InsertEntryByPosition |  | yes | read (children kept in name, date or position order; Drongo orders each listing by the directory's ordering (test a_scope_ordering_orders_each_directory_and_a_descending_one_walks_it_backward)) |
| InsertEntryInTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| InterpretAnyError |  | yes | n/a (turns Filing, Authentication and Clearinghouse errors into texts: fsadm5 works as a Filing client of its own server; Drongo's Executive changes its store directly) |
| InterpretAuthenticationError |  | yes | n/a (turns Filing, Authentication and Clearinghouse errors into texts: fsadm5 works as a Filing client of its own server; Drongo's Executive changes its store directly) |
| InterpretClearinghouseError |  | yes | n/a (turns Filing, Authentication and Clearinghouse errors into texts: fsadm5 works as a Filing client of its own server; Drongo's Executive changes its store directly) |
| interprete_authentication_error |  | yes | read (simple credentials checked with the Authentication Service, distinguished name from the Clearinghouse; Drongo checks in-process (ProcessSimpleAuth)) |
| interprete_authentication_problem |  | yes | read (simple credentials checked with the Authentication Service, distinguished name from the Clearinghouse; Drongo checks in-process (ProcessSimpleAuth)) |
| InterpretFilingError |  | yes | n/a (turns Filing, Authentication and Clearinghouse errors into texts: fsadm5 works as a Filing client of its own server; Drongo's Executive changes its store directly) |
| invisible_file_p |  | yes | checked (.XNSDirContent and attribute files are no children (tree::is_clutter)) |
| iRenameHandles |  | yes | read (handles follow a moved or renamed file (Service::moved)) |
| is3PartName |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| is_current_context_locked |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| is_failure |  | yes | n/a (attribute sequence and status helpers) |
| Is_Member |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| is_not_failure |  | yes | n/a (attribute sequence and status helpers) |
| is_not_success |  | yes | n/a (attribute sequence and status helpers) |
| is_service_root |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| is_success |  | yes | n/a (attribute sequence and status helpers) |
| is_symbolic_link |  | yes | read (RetrieveBytes on a symbolic link RangeError [unreasonable], Serialize sends null content; Drongo makes no links) |
| is_type |  | yes | checked (text LF to CR on the way out; host file type from its first bytes (tests a_host_text_file_is_retrieved_with_line_feeds_as_carriage_returns_and_a_stored_one_as_stored, a_host_file_is_typed_by_its_first_bytes_and_made_by_nobody_in_particular)) |
| is_unix_directory |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| IsAccessTypeKnown |  | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| IsAsciiStr |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| IsCurrentLoggedInUser |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| isDefFields |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| IsDeviceFull |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| IsDirectory |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| isEmpty |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| IsExclusivelyLocked |  | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| IsExplicitName |  | yes | checked (Open by fileID, name and version, pathname (Service::identify, parse_pathname; test open_in_a_directory_needs_a_name_pathname_or_file_id_and_passes_over_other_attributes, a_file_id_opens_its_file_whatever_parent_id_comes_with_it)) |
| isExtAttr |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| IsFidTableConsistent |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| IsFsSharedMemIDValid |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| isFullQual |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| IsIllegalChar |  | yes | checked (new drawer name: at most 100, IsIllegalChar # : ; < ' > [ * ] , refused with "Illegal character." and asked again; Drongo refuses / and \ too (test a_new_drawer_name_with_an_illegal_character_is_asked_again)) |
| IsMember |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| IsMember_NoAlias |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| IsMemberOfGroup |  | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| IsMembershipCacheEntry |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| isNSNdefault |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| IsNullCompInChName |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| IsNullCompInChNameStr |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| IsSymbolicLink |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| isValidChar |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| IsXnsAsciiFile |  | yes | checked (text LF to CR on the way out; host file type from its first bytes (tests a_host_text_file_is_retrieved_with_line_feeds_as_carriage_returns_and_a_stored_one_as_stored, a_host_file_is_typed_by_its_first_bytes_and_made_by_nobody_in_particular)) |
| isYNdefault |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| ItemToString |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| itoa |  | yes | n/a (string, number and time helpers) |
| KillAllChildrenProcesses |  | yes | n/a (UNIX process and environment handling (daemons, signals, tty, environment, message catalog, trace output)) |
| l_allfeat |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_any_set |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_asc_date |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_basic_conn |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_bin_date |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_br |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_check |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_checkoff |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_cksum_ok |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_clr_rcv_queue |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_conn_msg |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_connect |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_connect_port |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_crypt |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_date |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_extract_date |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_featon |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_get_cksum |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_get_date |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_get_id |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_get_lfile |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_get_port |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_getattr |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_getattr_init |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_getexp |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_handshake |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_hbs |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_host |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_init_file |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_int_month |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_key |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_lfclose |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_lfgets |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_lfseek |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_master_list_lfp |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_modify |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_movelong |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_msg_cksum |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_msgrdy |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_open_file |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_parse_feature_line |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_parse_server_line |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_rcvheart |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_rcvmsg |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_rcvmsg_type |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_read_lfile |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_select_one |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_sndmsg |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_start_ok |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_str_crypt |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_str_dcrypt |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_string_key |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_upgrade_feat |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| l_zinit |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lis_getunitid |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| ListDesktops |  | yes | checked (List Desktops and Delete Desktop (test desktops_are_listed_and_deleted_and_their_directory_cannot_be)) |
| ListFileDrawers |  | yes | checked (List File Drawers: owner, size, access list with permissions (test a_file_drawer_is_added_with_an_access_list_and_listed_as_the_guide_shows)) |
| ListVolumes |  | yes | read (Create Volume / List Volumes: SDS volumes are local names (at most 40, ASCII, no IsIllegalChar characters); Drongo volumes are Clearinghouse names as on Services (COVERAGE File Service, fsadm5)) |
| lm_auth_data |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_check |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_checkout |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_disconn |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_display |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_errstring |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_flush_config |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_get_config |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_getid_type |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_hostname |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_idle |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_init |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_lic_where |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_master_list |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_next_conf |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_perror |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_set_attr |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_setup |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_status |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_test_conf |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_timer |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| lm_username |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| load_configuration_file |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| local_address |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| local_address_with_net |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| lock_allocation_table |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| lock_context |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| lock_context_and_allocation |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| lock_file_locks |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| LockFile |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| LockXNSVolumeLocation |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| LongCardinalToAttr |  | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| Lookup_CHServers_Address |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Lookup_WellKnown_CHServers |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| LookupDistinguishedName |  | yes | read (simple credentials checked with the Authentication Service, distinguished name from the Clearinghouse; Drongo checks in-process (ProcessSimpleAuth)) |
| LookupObject |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| LookupObjectAndCHAddress |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| LookupServiceRoot |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| lowercase |  | yes | n/a (C library and string helpers) |
| lowercasen |  | yes | n/a (C library and string helpers) |
| lu_getdtablesize |  | yes | n/a (C library and string helpers) |
| lu_gethostid |  | yes | n/a (C library and string helpers) |
| main |  | yes | n/a (UNIX process and environment handling (daemons, signals, tty, environment, message catalog, trace output)) |
| make01YN |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| MakeAttributesWithTypes |  | yes | n/a (attribute sequence and status helpers) |
| MakeAuth1SimCredsVer |  | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| MakeChoiceList |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| MakeDataFileName |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| MakeDirectoryName |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| MakeEntryFromAttributes |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| MakeEntryFromFile |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| MakeFileName |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| MakeLocalAddressString |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| MakeOplogPath |  | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| MakeScavLogPath |  | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| MakeSimCredsAndVer |  | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| MakeSimCredsVer |  | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| MakeSimpleCredsAndVerifier |  | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| MakeSpaceString |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| MakeUnixName |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| MakeVersion |  | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| makeYN01 |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| MaskPosition |  | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| MemberFromString |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| MembershipCacheMaint |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| MergeAttributeSequences |  | yes | checked (client attributes over defaults (tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, files_inside_a_deserialized_tree_take_their_places_and_a_data_file_makes_no_children)) |
| MergeAttrSeqsAndClear |  | yes | checked (client attributes over defaults (tests files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept, files_inside_a_deserialized_tree_take_their_places_and_a_data_file_makes_no_children)) |
| MesDecRan |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| MesEntCom |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| MesInvCho |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| MesMaxLen |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| MesMinLen |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| MesMore |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| MesMustSp |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| MesOutRan |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| MesParReq |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| MesSiChar |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| MesStrLong |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| MidPosWithEnd |  | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| MidPosWithStart |  | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| mkStr |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| MoreText |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| MoveFile |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| NameFromString |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| NetAccessError |  | yes | n/a (turns Filing, Authentication and Clearinghouse errors into texts: fsadm5 works as a Filing client of its own server; Drongo's Executive changes its store directly) |
| new_local_address |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| NewPositionForEntry |  | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| NewVolumePath |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| NoAccess |  | yes | n/a (turns Filing, Authentication and Clearinghouse errors into texts: fsadm5 works as a Filing client of its own server; Drongo's Executive changes its store directly) |
| nop |  | yes | n/a (UNIX process and environment handling (daemons, signals, tty, environment, message catalog, trace output)) |
| NoSuchObject |  | yes | n/a (turns Filing, Authentication and Clearinghouse errors into texts: fsadm5 works as a Filing client of its own server; Drongo's Executive changes its store directly) |
| NoSuchProperty |  | yes | n/a (turns Filing, Authentication and Clearinghouse errors into texts: fsadm5 works as a Filing client of its own server; Drongo's Executive changes its store directly) |
| NullAttribute |  | yes | n/a (attribute sequence and status helpers) |
| OffLineVolume |  | yes | checked (volume state on-line/off-line; Drongo as SDS (test a_volume_taken_offline_serves_no_drawers_until_online_again)) |
| OnlineVolume |  | yes | checked (volume state on-line/off-line; Drongo as SDS (test a_volume_taken_offline_serves_no_drawers_until_online_again)) |
| OpenByFID |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| OpenCourierStream |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| OpenDbm |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| OpenDesktopDir |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| OpenFIDtable |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| OpenFilingSession |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| openmsgfile |  | yes | n/a (UNIX process and environment handling (daemons, signals, tty, environment, message catalog, trace output)) |
| OpenRoot |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| OrderingToAttr |  | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| our_bdt_read_abort |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_bdt_read_end |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_bdt_read_fill_buffer |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_bdt_read_init |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_bdt_write_abort |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_bdt_write_end |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_bdt_write_flush_buffer |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_bdt_write_init |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_cour_bdt_read |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| our_cour_bdt_write |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| ParentPathName |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| password_prompt |  | yes | n/a (debug and console printing) |
| PositionToAttr |  | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| PositionUnavailableError |  | yes | read (InsertionError [positionUnavailable]: Drongo never runs out of positions) |
| PostTime |  | yes | n/a (string, number and time helpers) |
| PreAllocateAccelFileSeq |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| PrefixSpecialChars |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| PreForkCheckPointAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| Print_Bytes |  | yes | n/a (debug and console printing) |
| Print_Bytes_Bit |  | yes | n/a (debug and console printing) |
| Print_Bytes_Decimal |  | yes | n/a (debug and console printing) |
| Print_Bytes_Octal |  | yes | n/a (debug and console printing) |
| PrintAccelTable |  | yes | n/a (debug and console printing) |
| printbytes |  | yes | n/a (debug and console printing) |
| PrintDesktopInfoSequence |  | yes | checked (List Desktops and Delete Desktop (test desktops_are_listed_and_deleted_and_their_directory_cannot_be)) |
| PrintDirTable |  | yes | n/a (debug and console printing) |
| PrintEntry |  | yes | n/a (debug and console printing) |
| PrintFileDrawerInfoSequence |  | yes | checked (List File Drawers: owner, size, access list with permissions (test a_file_drawer_is_added_with_an_access_list_and_listed_as_the_guide_shows)) |
| PrintIntAccessList |  | yes | checked (List File Drawers: owner, size, access list with permissions (test a_file_drawer_is_added_with_an_access_list_and_listed_as_the_guide_shows)) |
| PrintPercentDone |  | yes | read (Scavenge Volume and its log: rebuilds the fid table and attribute files of the UNIX store; Drongo scavenges its own store (volumes::scavenge, test scavenge_puts_a_damaged_volume_right_and_its_log_names_each_problem)) |
| PrintProperties |  | yes | n/a (debug and console printing) |
| PrintSessionInfoSequence |  | yes | checked (Show Activity: the File Service sessions (test activity_and_statistics_show_the_file_service_connections_and_counts)) |
| printSessionInfoStruct |  | yes | checked (Show Activity: the File Service sessions (test activity_and_statistics_show_the_file_service_connections_and_counts)) |
| PrintStringName |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| PrintVolumeInfoSequence |  | yes | read (Create Volume / List Volumes: SDS volumes are local names (at most 40, ASCII, no IsIllegalChar characters); Drongo volumes are Clearinghouse names as on Services (COVERAGE File Service, fsadm5)) |
| Process_Aut2_ErrorCodes |  | yes | n/a (turns Filing, Authentication and Clearinghouse errors into texts: fsadm5 works as a Filing client of its own server; Drongo's Executive changes its store directly) |
| Process_Clr3_ErrorCodes |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| ProcessDirChildren |  | yes | checked (read on a whole subtree for Copy and Serialize (Service::require_subtree)) |
| PromoteLock |  | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| PropagateSubtreeChanges |  | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| PseudoMain |  | yes | n/a (UNIX process and environment handling (daemons, signals, tty, environment, message catalog, trace output)) |
| PurgeAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| RaiseFsAdminError |  | yes | n/a (turns Filing, Authentication and Clearinghouse errors into texts: fsadm5 works as a Filing client of its own server; Drongo's Executive changes its store directly) |
| RaiseScsxErrors |  | yes | n/a (turns Filing, Authentication and Clearinghouse errors into texts: fsadm5 works as a Filing client of its own server; Drongo's Executive changes its store directly) |
| ReadAccelFile |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| ReadAttributeFile |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ReadAttributeFilei |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ReadAttrPrtDebugInfo |  | yes | n/a (debug and console printing) |
| ReadEntry |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| ReadProfile |  | yes | read (File Service profile (Show/Change Profile): SDS keeps its own profile file; Drongo follows the Services profile) |
| real_text_file_p |  | yes | n/a (not called) |
| RebuildFID |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| RebuildFidTable |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| RebuildPath |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| RebuildSubTreeSize |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| RebuildVolumeFidTable |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| RecordChildPid |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| RecordMainServerPid |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| RecordPid |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| RecursiveFidUpdate |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| RegisterVolume |  | yes | read (registers the volume (and the server) in the Clearinghouse; Drongo registers volumes with their service (refresh_services)) |
| RegStopServiceCmd |  | yes | read (Stop Service: stops the UNIX file server process and its volume sessions; Drongo stops the service in-process (Executive Stop Service)) |
| RejectErrorToString |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| release |  | yes | n/a (not called or log plumbing) |
| release_context_locks |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| ReleaseAllContextsLocks |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| ReleaseExclusiveImplicitLock |  | yes | checked (implicit locks per call, fileInUse (Service::implicit; tests another_sessions_exclusive_lock_stops_reading_and_its_share_lock_stops_changing, serialize_checks_read_on_the_tree_before_its_sink_takes_a_null_one_and_stops_at_a_locked_file)) |
| ReleaseExclusiveLock |  | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| ReleaseSharedImplicitLock |  | yes | checked (implicit locks per call, fileInUse (Service::implicit; tests another_sessions_exclusive_lock_stops_reading_and_its_share_lock_stops_changing, serialize_checks_read_on_the_tree_before_its_sink_takes_a_null_one_and_stops_at_a_locked_file)) |
| ReleaseSharedLock |  | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| remote_address |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| RemoveAttributeFromSequence |  | yes | n/a (attribute sequence and status helpers) |
| removeBlanks |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| RemoveEntry |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| RemoveNullAttributesFromSequence |  | yes | n/a (attribute sequence and status helpers) |
| RenameDaemons |  | yes | n/a (UNIX process and environment handling (daemons, signals, tty, environment, message catalog, trace output)) |
| RenameFidTable |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| RenameHandles |  | yes | read (handles follow a moved or renamed file (Service::moved)) |
| RenameOpLog |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| ReportSessionInfos |  | yes | checked (Show Activity: the File Service sessions (test activity_and_statistics_show_the_file_service_connections_and_counts)) |
| reset_continuance_timer |  | yes | checked (3000 s idle ends the server process and its sessions; Continue 600 s) |
| ResetFIDInconsistent |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| ResetLogAndFree |  | yes | n/a (SDS operation and scavenger logs (crash recovery of the accelerator files)) |
| ResolveEntry |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| restore_context |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| restore_current_context |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| Retrieve_Chs_Data |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| ReturnAccessError |  | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnArgumentError |  | yes | n/a (not called) |
| ReturnAttributeTypeError |  | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnAttributeValueError |  | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnAuthenticationError |  | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnConnectionError |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| ReturnControlTypeError |  | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnControlValueError |  | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnHandleError |  | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnInsertionError |  | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnNoSuchProcedureValueError |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| ReturnRangeError |  | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnScopeTypeError |  | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnScopeValueError |  | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnServiceError |  | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnSessionError |  | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnSpaceError |  | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnTransferError |  | yes | checked (Filing errors and their arguments (Fail::outcome; every test asserting an abort)) |
| ReturnUndefinedError |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| reverse |  | yes | n/a (string, number and time helpers) |
| RPC_End_CleanUp |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| RPC_Start |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| rpc_Timeout |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| SaveAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| SaveExtAttributes |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| SaveFsSharedMemID |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| ScavCheckAttribute |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| Scavenge |  | yes | read (Scavenge Volume and its log: rebuilds the fid table and attribute files of the UNIX store; Drongo scavenges its own store (volumes::scavenge, test scavenge_puts_a_damaged_volume_right_and_its_log_names_each_problem)) |
| Search_For_Member |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| SegViolationSignalHandler |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| SelfRegister |  | yes | read (registers the volume (and the server) in the Clearinghouse; Drongo registers volumes with their service (refresh_services)) |
| SelfRegister0 |  | yes | read (registers the volume (and the server) in the Clearinghouse; Drongo registers volumes with their service (refresh_services)) |
| SendContinue |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| ServerExit |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| ServerStart |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Set_CHS_Address |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| set_continuance_timer |  | yes | checked (3000 s idle ends the server process and its sessions; Continue 600 s) |
| set_filedate_from_xns |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| set_home_address |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| Set_String_To_Lowercase |  | yes | n/a (C library and string helpers) |
| SetAccess |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| SetAccessType |  | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| SetCachedFilingSession |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| SetExclusiveImplicitLock |  | yes | checked (implicit locks per call, fileInUse (Service::implicit; tests another_sessions_exclusive_lock_stops_reading_and_its_share_lock_stops_changing, serialize_checks_read_on_the_tree_before_its_sink_takes_a_null_one_and_stops_at_a_locked_file)) |
| SetExclusiveLock |  | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| SetFIDInconsistent |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| SetFileModeBit |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| SetGroupExecBit |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| SetNodeLimit |  | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| SetNodePath |  | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| SetNodeSize |  | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| SetScavengerVolume |  | yes | read (Scavenge Volume and its log: rebuilds the fid table and attribute files of the UNIX store; Drongo scavenges its own store (volumes::scavenge, test scavenge_puts_a_damaged_volume_right_and_its_log_names_each_problem)) |
| SetSharedImplicitLock |  | yes | checked (implicit locks per call, fileInUse (Service::implicit; tests another_sessions_exclusive_lock_stops_reading_and_its_share_lock_stops_changing, serialize_checks_read_on_the_tree_before_its_sink_takes_a_null_one_and_stops_at_a_locked_file)) |
| SetSharedLock |  | yes | checked (handle locks: a session's own never conflict, exclusive/shared fileInUse (Service::lockable; tests a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own, change_controls_changes_only_the_controls_it_names)) |
| SetSizeLimit |  | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| SetWorldExecBit |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| SetXNSDefaultsFromEnv |  | yes | n/a (UNIX process and environment handling (daemons, signals, tty, environment, message catalog, trace output)) |
| ShiftAttrSeq |  | yes | n/a (attribute sequence and status helpers) |
| ShowActivityCmd |  | yes | checked (Show Activity: the File Service sessions (test activity_and_statistics_show_the_file_service_connections_and_counts)) |
| ShowHostAddress |  | yes | n/a (debug and console printing) |
| ShowScavengerLog |  | yes | read (Scavenge Volume and its log: rebuilds the fid table and attribute files of the UNIX store; Drongo scavenges its own store (volumes::scavenge, test scavenge_puts_a_damaged_volume_right_and_its_log_names_each_problem)) |
| ShowService |  | yes | n/a (debug and console printing) |
| SigChildSignalHandler |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| SortAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| StopFileServerProcess |  | yes | n/a (UNIX process and environment handling (daemons, signals, tty, environment, message catalog, trace output)) |
| StopService |  | yes | read (Stop Service: stops the UNIX file server process and its volume sessions; Drongo stops the service in-process (Executive Stop Service)) |
| StopServiceCmd |  | yes | read (Stop Service: stops the UNIX file server process and its volume sessions; Drongo stops the service in-process (Executive Stop Service)) |
| StopServiceSignalHandler_Child |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| StopServiceSignalHandler_MainServer |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| StoreAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| str_to_bin |  | yes | n/a (C library and string helpers) |
| strcmpci |  | yes | n/a (C library and string helpers) |
| strcount |  | yes | n/a (string, number and time helpers) |
| string_to_hexa |  | yes | n/a (string, number and time helpers) |
| string_to_property |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| StringFromName |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| StringToAttr |  | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| StringToItem |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| stringtotype |  | yes | n/a (C library and string helpers) |
| strinsert |  | yes | n/a (C library and string helpers) |
| StripUnixPath |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| strong_key_does_not_exists |  | yes | n/a (Authentication client stubs; Drongo checks credentials in-process (xns::authentication)) |
| SubtractRootSizes |  | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| SubtreeSizeUtility |  | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| SuspiciousXnsNameInEntry |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| TableEntryFilename |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| TempAttrToOrdering |  | yes | read (Serialize normalises ordering and user-name attributes before writing (GetSerAttributes); not traced to values) |
| TerminateVolumeSessions |  | yes | read (Stop Service: stops the UNIX file server process and its volume sessions; Drongo stops the service in-process (Executive Stop Service)) |
| termset |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| TheOnlyPid |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| TIisprint |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| TimeStampCurrentContext |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| to_external_handle |  | yes | checked (handles: invalid HandleError [invalid], null where disallowed [nullDisallowed] (Service::handle)) |
| ToLower |  | yes | n/a (C library and string helpers) |
| TPN_equal |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| TranslateIndex |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| TranslatePrompt |  | yes | n/a (TextInput prompt library (line editing, choices, yes/no, messages); Drongo's Executive has its own (exec::term), compared under Executive command line) |
| TraverseSTTree |  | yes | checked (the drawer's subtreeSizeLimit (allocationExceeded) and the disk (mediumFull) (tests a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded, a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused)) |
| typetostring |  | yes | n/a (C library and string helpers) |
| unix_raise |  | yes | checked (host errno to Filing error (test a_host_error_becomes_the_filing_error_sds_raises_for_it)) |
| unix_to_xnstime |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| UnixToXnsName |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| UnixToXnsPathname |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| unlock_allocation_table |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| unlock_context |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| unlock_context_and_allocation |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| unlock_current_context |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| unlock_file_locks |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| UnlockXNSVolumeLocation |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| UnMaskPosition |  | yes | read (SDS computes a position between neighbours (words up to 32767), InsertionError [positionUnavailable] when none is left; Drongo numbers files in the order they come and keeps a given position, so the order is the same but the words differ) |
| UnsetFileModeBit |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| UnsetGroupExecBit |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| UnsetWorldExecBit |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| UnsetXNSDefaultsFromEnv |  | yes | n/a (UNIX process and environment handling (daemons, signals, tty, environment, message catalog, trace output)) |
| UpdateAccessFromEntry |  | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| UpdateAttributeFile |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| UpdateContextAccessRights |  | yes | checked (a handle's access control limits its rights (Service::effective; test a_handle_opened_for_reading_only_may_not_write_and_gets_its_controls_back_one_by_one)) |
| UpdateEntryFromAccess |  | yes | n/a (Filing 5 / Clearinghouse client plumbing of fsadm5 (sessions, handles, attribute and access-list conversion); Drongo's Executive changes its store directly (volumes.rs)) |
| UpdateEntryInAccelTable |  | yes | n/a (SDS per-directory accelerator index file; Drongo reads the host directory and its .xns-attributes) |
| UpdateEntryPosition |  | yes | read (children kept in name, date or position order; Drongo orders each listing by the directory's ordering (test a_scope_ordering_orders_each_directory_and_a_descending_one_walks_it_backward)) |
| UpdateMembershipCache |  | yes | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| UpdateUnixPathForFileID |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| uppercase |  | yes | n/a (C library and string helpers) |
| uppercasen |  | yes | n/a (C library and string helpers) |
| user_prompt |  | yes | n/a (debug and console printing) |
| UserMatches |  | yes | checked (administrator has all; own list else inherited up to the drawer; names then groups, rights granted by any matching entry (Service::rights; test a_file_access_list_decides_and_one_without_takes_its_directorys_default)) |
| UserToAttr |  | yes | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| vcsc |  | yes | n/a (UNIX process and environment handling (daemons, signals, tty, environment, message catalog, trace output)) |
| verifier_from_context |  | yes | checked (strong verifier kept per session, never refused after Logon (test a_session_is_known_by_its_token_whatever_verifier_comes_with_it)) |
| verifier_to_context |  | yes | checked (strong verifier kept per session, never refused after Logon (test a_session_is_known_by_its_token_whatever_verifier_comes_with_it)) |
| VerifyLicence |  | yes | n/a (FLEXlm software licensing (out of scope)) |
| WeLockedContext |  | yes | n/a (UNIX processes, signals, shared memory and context locking) |
| WildCardInName |  | yes | checked (owner and access-list names: in the Clearinghouse (distinguished name), wildcard parts whole and ordered, named domain must exist (test owners_and_access_list_names_are_checked_in_the_clearinghouse_as_fsadm5_does)) |
| WriteAttribute |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| WriteProfile |  | yes | read (File Service profile (Show/Change Profile): SDS keeps its own profile file; Drongo follows the Services profile) |
| WriteResultToLog |  | yes | read (Scavenge Volume and its log: rebuilds the fid table and attribute files of the UNIX store; Drongo scavenges its own store (volumes::scavenge, test scavenge_puts_a_damaged_volume_right_and_its_log_names_each_problem)) |
| xns_ctime |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| xns_to_unixtime |  | yes | n/a (host storage of files and attributes (SDS attribute files, file-ID table, UNIX names and modes); Drongo keeps files on the host with .xns-attributes (filing::tree)) |
| XNSCatFF00 |  | yes | n/a (C library and string helpers) |
| XNSFormatTime |  | yes | n/a (string, number and time helpers) |
| XNSMatch |  | yes | read (case-insensitive pattern match: * any run, # any one character, ' quotes the next; nothing in fsadm5 or 58adm calls it) |
| XNSVolumeLocation |  | yes | n/a (UNIX store internals (fid tables, attribute files, operation log, volume location lock, dbm); Drongo keeps its store in SQLite and host folders) |
| XOR_64_Bit |  | yes | n/a (DES and password hashing primitives; Drongo has its own in xns::authentication) |

## gapbase-p3.v3: GAP 3 server (SDS 12 copy stripped) (51/52)

Drongo: src/xns/gap.rs

| Function | SDS 12 | SDS 14 | Status |
|---|---|---|---|
| Allocate |  | yes | n/a (memory allocator and garbage collector) |
| cour_active |  | yes | n/a (Courier multiplexer library (UNIX transport); Drongo has its own Courier (xns::courier)) |
| cour_addr_req |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_bdt_finish |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_bdt_fork |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_begin_passthru |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_begin_passthru_when_idle |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_client_request |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_close_conn |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_del_value |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_end_passthru |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_enter_service |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_establish_conn |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_establish_service |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_get_ret |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_get_value |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_handoff_fork |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_open_fd |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_poll_service |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_quiet |  | yes | n/a (Courier multiplexer library (UNIX transport); Drongo has its own Courier (xns::courier)) |
| cour_quit_service |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_raise |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_register_helper |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_rem_addr_req |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_reset_uid |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_retrieve_item |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_send_call |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_send_call_get_ret |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_send_noproc_return |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_send_return |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_server_countdown |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_set_value |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_special_handoff_fork |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_timer |  | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| Deallocate |  | yes | n/a (memory allocator and garbage collector) |
| Gap3_Create |  | yes | checked (terminal session kinds, two transports, service, errors 0/2/17/19/20) |
| Gap3_Delete |  | yes | checked (does nothing, as Drongo's (procedure 3 returns)) |
| Gap3_Reset |  | yes | checked (does nothing, as Drongo's (procedure 0 returns)) |
| get_pty_name |  | yes | n/a (UNIX pseudo-terminal naming) |
| handle_child |  | yes | n/a (UNIX child reaping (login process)) |
| interrupt |  | yes | checked (interrupt attention: p3.v3 flushes the pty and sends the terminal's interrupt; Drongo sends Ctrl-C to the terminal (xns::gap Session::attention)) |
| main |  | yes | read (registers Gap3 (program 3, version 3) with the Courier multiplexer; Drongo's dispatcher serves GAP 2 and 3 (xns::gap::call)) |
| netflush |  | yes | n/a (writes buffered pty output to the connection; Drongo sends each output chunk as it comes (Session::poll)) |
| ptyflush |  | yes | n/a (writes buffered network input to the pty) |
| rmut |  | yes | n/a (UNIX utmp entry removal at logout) |
| server_Gap3_Create |  | yes | checked (Create: session parameters, two transports (service then teletype), service 0-3 else serviceNotFound; compared in COVERAGE (Remote System Administration)) |
| server_Gap3_Delete |  | yes | checked (unmarshals a session handle and returns; Drongo returns) |
| server_Gap3_establish_another |  | yes | n/a (Courier multiplexer re-registration (UNIX process per connection)) |
| server_Gap3_Reset |  | yes | checked (returns; Drongo returns) |
| t_snd_mediumup |  | yes | checked (mediumUp attention once the session is up (test create_for_the_administrator_turns_the_connection_into_a_terminal_session)) |
| telnet |  | yes | checked (session loop: interrupt, areYouThere/iAmHere, cleanup attention answered with cleanup then the workstation's end, mediumDown ends (tests a_workstations_cleanup_is_answered_with_a_cleanup_and_its_end_with_the_end_reply, medium_down_from_the_workstation_ends_the_session)) |
| wsname |  | yes | n/a (builds the workstation's name for the UNIX login record (utmp host)) |

## scsx-58adm: Executive (23/318)

Drongo: src/exec

| Function | SDS 12 | SDS 14 | Status |
|---|---|---|---|
| abort | yes |  | **open** |
| access | yes |  | **open** |
| alarm | yes |  | **open** |
| asctime | yes |  | **open** |
| atoi | yes |  | **open** |
| authnone_create | yes |  | **open** |
| bcmp | yes |  | **open** |
| bcopy | yes |  | **open** |
| binary_to_decimal_fraction | yes |  | **open** |
| binary_to_decimal_integer | yes |  | **open** |
| bind | yes |  | **open** |
| bindresvport | yes |  | **open** |
| bzero | yes |  | **open** |
| calloc | yes |  | **open** |
| catclose | yes |  | **open** |
| catgetmsg | yes |  | **open** |
| catgets | yes |  | **open** |
| catopen | yes |  | **open** |
| cerror | yes |  | **open** |
| cfree | yes |  | **open** |
| CharTranslation_Iso_To_Xerox | yes | yes | **open** |
| CharTranslation_Xerox_To_Iso | yes | yes | **open** |
| chdir | yes |  | **open** |
| check_valid | yes | yes | **open** |
| Cleanup_58adm |  | yes | **open** |
| clntudp_bufcreate | yes |  | **open** |
| clntudp_create | yes |  | **open** |
| close | yes |  | **open** |
| closedir | yes |  | **open** |
| closelog | yes |  | **open** |
| connect | yes |  | **open** |
| copy_file | yes | yes | checked (Copy (tests folders_move_and_copy_keep_their_contents_and_a_moved_file_keeps_its_id, replace_renews_created_and_a_copy_keeps_created_but_takes_the_next_version)) |
| CR_expand | yes | yes | read |
| ctime | yes |  | **open** |
| decimal_round | yes |  | **open** |
| decimal_to_binary_fraction | yes |  | **open** |
| decimal_to_binary_integer | yes |  | **open** |
| decimal_to_double | yes |  | **open** |
| decimal_to_extended | yes |  | **open** |
| decimal_to_quadruple | yes |  | **open** |
| decimal_to_single | yes |  | **open** |
| decimal_to_unpacked | yes |  | **open** |
| dgettext | yes |  | **open** |
| do_command | yes | yes | **open** |
| double_to_decimal | yes |  | **open** |
| dup | yes |  | **open** |
| dup2 | yes |  | **open** |
| econvert | yes |  | **open** |
| edit_value | yes | yes | **open** |
| endnetgrent | yes |  | **open** |
| endpwent | yes |  | **open** |
| etext | yes |  | n/a (memory allocator and garbage collector) |
| execl | yes |  | **open** |
| execlp | yes |  | **open** |
| execv | yes |  | **open** |
| execve | yes |  | **open** |
| execvp | yes |  | **open** |
| exit | yes |  | **open** |
| expand_filename | yes | yes | **open** |
| f_prealloc | yes |  | **open** |
| fclose | yes |  | **open** |
| fcntl | yes |  | **open** |
| fconvert | yes |  | **open** |
| fdopen | yes |  | **open** |
| fflush | yes |  | **open** |
| fgetc | yes |  | **open** |
| fgets | yes |  | **open** |
| file_to_decimal | yes |  | **open** |
| fill_array | yes | yes | **open** |
| flash_qm | yes | yes | checked ((9ef9afe)) |
| flock | yes |  | **open** |
| fopen | yes |  | **open** |
| fork | yes |  | **open** |
| fprintf | yes |  | **open** |
| fprofile | yes | yes | **open** |
| fputc | yes |  | **open** |
| fputs | yes |  | **open** |
| fread | yes |  | **open** |
| free | yes |  | **open** |
| freespace | yes |  | **open** |
| freopen | yes |  | **open** |
| fscanf | yes |  | **open** |
| fseek | yes |  | **open** |
| fstat | yes |  | **open** |
| ftell | yes |  | **open** |
| fwrite | yes |  | **open** |
| gconvert | yes |  | **open** |
| gcvt | yes |  | **open** |
| get_58adm_permlist | yes | yes | **open** |
| get_asyncState | yes | yes | **open** |
| get_cksum | yes | yes | **open** |
| get_entry | yes | yes | **open** |
| get_mtime | yes | yes | **open** |
| get_o_veri | yes | yes | **open** |
| get_tty | yes | yes | n/a (debug and console printing) |
| get_version | yes | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| getcwd | yes |  | **open** |
| getdents | yes |  | **open** |
| getdomainname | yes |  | **open** |
| getdtablesize | yes |  | **open** |
| getenv | yes |  | **open** |
| geteuid | yes |  | **open** |
| gethome | yes | yes | **open** |
| getlocale_ctype | yes |  | **open** |
| getlocale_numeric | yes |  | **open** |
| getnetgrent | yes |  | **open** |
| getpgrp | yes |  | **open** |
| getpid | yes |  | **open** |
| getpwent | yes |  | **open** |
| getpwnam | yes |  | **open** |
| getpwuid | yes |  | **open** |
| getsockname | yes |  | **open** |
| gettext | yes |  | **open** |
| gettimeofday | yes |  | **open** |
| gmtime | yes |  | **open** |
| index | yes |  | **open** |
| init_mode_x | yes | yes | **open** |
| init_statics | yes |  | **open** |
| initialize | yes | yes | **open** |
| innetgr | yes |  | **open** |
| ioctl | yes |  | **open** |
| is_exe | yes | yes | **open** |
| isalnum | yes |  | n/a (C library and string helpers) |
| isalpha | yes |  | n/a (C library and string helpers) |
| isascii | yes |  | n/a (C library and string helpers) |
| isatty | yes |  | **open** |
| iscntrl | yes |  | n/a (C library and string helpers) |
| isdigit | yes |  | n/a (C library and string helpers) |
| isgraph | yes |  | n/a (C library and string helpers) |
| islower | yes |  | n/a (C library and string helpers) |
| isprint | yes |  | n/a (C library and string helpers) |
| ispunct | yes |  | n/a (C library and string helpers) |
| isspace | yes |  | n/a (C library and string helpers) |
| isupper | yes |  | n/a (C library and string helpers) |
| isxdigit | yes |  | n/a (C library and string helpers) |
| kill | yes |  | **open** |
| killpg | yes |  | **open** |
| ld_double | yes |  | **open** |
| ld_float | yes |  | **open** |
| ld_int | yes |  | **open** |
| link | yes |  | **open** |
| list_all_commands | yes | yes | checked (help listing (9ef9afe)) |
| list_selected_commands | yes | yes | checked ("No such command available") |
| loadmessages | yes |  | **open** |
| localdtconv | yes |  | **open** |
| localeconv | yes |  | **open** |
| localtime | yes |  | **open** |
| lookup | yes |  | **open** |
| lseek | yes |  | **open** |
| main | yes | yes | **open** |
| make_n_veri | yes | yes | **open** |
| make_valid_w_APROG | yes | yes | **open** |
| mallinfo | yes |  | **open** |
| malloc | yes |  | **open** |
| mallopt | yes |  | **open** |
| memccpy | yes |  | **open** |
| memchr | yes |  | **open** |
| memcpy | yes |  | **open** |
| memset | yes |  | **open** |
| mktime | yes |  | **open** |
| mmap | yes |  | **open** |
| modify_filename | yes | yes | **open** |
| munmap | yes |  | **open** |
| offtime | yes |  | **open** |
| open | yes |  | **open** |
| opendir | yes |  | **open** |
| openlocale | yes |  | **open** |
| openlog | yes |  | **open** |
| openmsgfile |  | yes | **open** |
| pclose | yes |  | **open** |
| perror | yes |  | **open** |
| pipe | yes |  | **open** |
| pmap_getport | yes |  | **open** |
| popen | yes |  | **open** |
| printf | yes |  | **open** |
| put_n_veri | yes | yes | **open** |
| putenv | yes |  | **open** |
| qeconvert | yes |  | **open** |
| qfconvert | yes |  | **open** |
| qgconvert | yes |  | **open** |
| quadruple_to_decimal | yes |  | **open** |
| read | yes |  | **open** |
| readdir | yes |  | **open** |
| realloc | yes |  | **open** |
| recvfrom | yes |  | **open** |
| rewind | yes |  | **open** |
| sbrk | yes |  | **open** |
| scanf | yes |  | **open** |
| select | yes |  | **open** |
| sendto | yes |  | **open** |
| set_mtime | yes | yes | **open** |
| setDSwitch | yes | yes | **open** |
| setitimer | yes |  | **open** |
| setlocale | yes |  | **open** |
| setlogmask | yes |  | **open** |
| setnetgrent | yes |  | **open** |
| setpwent | yes |  | **open** |
| setpwfile | yes |  | **open** |
| setreuid | yes |  | **open** |
| setuid | yes |  | **open** |
| sigblock | yes |  | **open** |
| signal | yes |  | **open** |
| sigpause | yes |  | **open** |
| sigsetmask | yes |  | **open** |
| sigvec | yes |  | **open** |
| sleep | yes |  | **open** |
| socket | yes |  | **open** |
| SPACE_expand | yes | yes | checked ((9ef9afe)) |
| split_up | yes | yes | **open** |
| sprintf | yes |  | **open** |
| sscanf | yes |  | **open** |
| st_double | yes |  | **open** |
| st_double_foreff | yes |  | **open** |
| st_float | yes |  | **open** |
| st_float_foreff | yes |  | **open** |
| st_int | yes |  | **open** |
| start | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| start_58adm | yes | yes | **open** |
| start_float | yes |  | **open** |
| stat | yes |  | **open** |
| strcat | yes |  | **open** |
| strchr | yes |  | **open** |
| strcmp | yes |  | **open** |
| strcpy | yes |  | **open** |
| strcspn | yes |  | **open** |
| strlen | yes |  | **open** |
| strncat | yes |  | **open** |
| strncmp | yes |  | **open** |
| strncpy | yes |  | **open** |
| strpbrk | yes |  | **open** |
| strrchr | yes |  | **open** |
| strspn | yes |  | **open** |
| strtok | yes |  | **open** |
| strtol | yes |  | **open** |
| syscall | yes |  | **open** |
| syslog | yes |  | **open** |
| system | yes |  | **open** |
| TerminationSignalHandler |  | yes | **open** |
| termset | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| textdomain | yes |  | **open** |
| time | yes |  | **open** |
| timegm | yes |  | **open** |
| timelocal | yes |  | **open** |
| timeoff | yes |  | **open** |
| toascii | yes |  | n/a (C library and string helpers) |
| tolower | yes |  | **open** |
| trace_argv | yes | yes | **open** |
| trace_close | yes | yes | **open** |
| trace_open | yes | yes | **open** |
| tzset | yes |  | **open** |
| tzsetwall | yes |  | **open** |
| ungetc | yes |  | **open** |
| unlink | yes |  | **open** |
| usingypmap | yes |  | **open** |
| utime | yes |  | **open** |
| utimes | yes |  | **open** |
| v1prot_dofirst | yes |  | **open** |
| v1prot_donext | yes |  | **open** |
| vcs | yes | yes | **open** |
| vcsr | yes | yes | **open** |
| vcsu | yes | yes | **open** |
| vcsv | yes | yes | **open** |
| vfork | yes |  | **open** |
| vsprintf | yes |  | **open** |
| vsyslog | yes |  | **open** |
| wait | yes |  | **open** |
| wait4 | yes |  | **open** |
| waitpid | yes |  | **open** |
| write | yes |  | **open** |
| writev | yes |  | **open** |
| xdr_accepted_reply | yes |  | **open** |
| xdr_bool | yes |  | **open** |
| xdr_bytes | yes |  | **open** |
| xdr_callhdr | yes |  | **open** |
| xdr_char | yes |  | **open** |
| xdr_datum | yes |  | **open** |
| xdr_des_block | yes |  | **open** |
| xdr_enum | yes |  | **open** |
| xdr_free | yes |  | **open** |
| xdr_int | yes |  | **open** |
| xdr_long | yes |  | **open** |
| xdr_netobj | yes |  | **open** |
| xdr_opaque | yes |  | **open** |
| xdr_opaque_auth | yes |  | **open** |
| xdr_pmap | yes |  | **open** |
| xdr_rejected_reply | yes |  | **open** |
| xdr_replymsg | yes |  | **open** |
| xdr_short | yes |  | **open** |
| xdr_string | yes |  | **open** |
| xdr_u_char | yes |  | **open** |
| xdr_u_int | yes |  | **open** |
| xdr_u_long | yes |  | **open** |
| xdr_u_short | yes |  | **open** |
| xdr_union | yes |  | **open** |
| xdr_void | yes |  | **open** |
| xdr_wrapstring | yes |  | **open** |
| xdr_yp_binding | yes |  | **open** |
| xdr_yp_inaddr | yes |  | **open** |
| xdr_ypbind_resp | yes |  | **open** |
| xdr_ypdomain_wrap_string | yes |  | **open** |
| xdr_ypmap_parms | yes |  | **open** |
| xdr_ypmap_wrap_string | yes |  | **open** |
| xdr_ypowner_wrap_string | yes |  | **open** |
| xdr_ypreq_key | yes |  | **open** |
| xdr_ypreq_nokey | yes |  | **open** |
| xdr_ypresp_key_val | yes |  | **open** |
| xdr_ypresp_val | yes |  | **open** |
| xdrmem_create | yes |  | **open** |
| XNSMatch | yes | yes | **open** |
| yp_bind | yes |  | **open** |
| yp_first | yes |  | **open** |
| yp_get_default_domain | yes |  | **open** |
| yp_ismapthere | yes |  | **open** |
| yp_match | yes |  | **open** |
| yp_next | yes |  | **open** |
| yp_softbind | yes |  | **open** |
| yp_unbind | yes |  | **open** |
| ypprot_err | yes |  | **open** |

## sdsbase-init_genesis: Genesis (16/29)

Drongo: src/genesis.rs

| Function | SDS 12 | SDS 14 | Status |
|---|---|---|---|
| a2i | yes | yes | **open** |
| activateinr | yes | yes | **open** |
| etext | yes |  | n/a (memory allocator and garbage collector) |
| fx_init_net | yes | yes | **open** |
| get_genesis_filename |  | yes | **open** |
| get_system_dir |  | yes | **open** |
| getnetworkid | yes | yes | **open** |
| hex_digit | yes | yes | **open** |
| hex_val | yes | yes | n/a (C library and string helpers) |
| isalnum | yes |  | n/a (C library and string helpers) |
| isalpha | yes |  | n/a (C library and string helpers) |
| isascii | yes |  | n/a (C library and string helpers) |
| iscntrl | yes |  | n/a (C library and string helpers) |
| isdigit | yes |  | n/a (C library and string helpers) |
| isgraph | yes |  | n/a (C library and string helpers) |
| islower | yes |  | n/a (C library and string helpers) |
| isprint | yes |  | n/a (C library and string helpers) |
| ispunct | yes |  | n/a (C library and string helpers) |
| isspace | yes |  | n/a (C library and string helpers) |
| isupper | yes |  | n/a (C library and string helpers) |
| isxdigit | yes |  | n/a (C library and string helpers) |
| main | yes | yes | **open** |
| rm_file | yes | yes | **open** |
| setnetworkid | yes | yes | **open** |
| start | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| toascii | yes |  | n/a (C library and string helpers) |
| usage | yes | yes | **open** |
| verify_dir | yes | yes | **open** |
| view_file | yes | yes | **open** |

## MailGV2Unix-gvxsend: GlobalView mail to Unix (SDS 12 only) (31/111)

Drongo: none

| Function | SDS 12 | SDS 14 | Status |
|---|---|---|---|
| add_hblklist | yes |  | n/a (memory allocator and garbage collector) |
| allocaobj | yes |  | n/a (memory allocator and garbage collector) |
| allochblk | yes |  | n/a (memory allocator and garbage collector) |
| allocobj | yes |  | n/a (memory allocator and garbage collector) |
| CopyNode | yes |  | **open** |
| CreateMenuList | yes |  | **open** |
| del_hblklist | yes |  | n/a (memory allocator and garbage collector) |
| EncodeBase64 | yes |  | **open** |
| EqualProc | yes |  | **open** |
| etext | yes |  | n/a (memory allocator and garbage collector) |
| expand_hp | yes |  | n/a (memory allocator and garbage collector) |
| FileStream_CreateUpdate | yes |  | **open** |
| FileStream_LockFileRead | yes |  | **open** |
| FileStream_LockFileWrite | yes |  | **open** |
| FileStream_OpenAppend | yes |  | **open** |
| FileStream_OpenRead | yes |  | **open** |
| FileStream_OpenUpdate | yes |  | **open** |
| FileStream_OpenWrite | yes |  | **open** |
| FileStream_RemoveFile | yes |  | **open** |
| FileStream_RenameFile | yes |  | **open** |
| FileStream_UnlockFileRead | yes |  | **open** |
| FileStream_UnlockFileWrite | yes |  | **open** |
| freehblk | yes |  | n/a (memory allocator and garbage collector) |
| gc_free | yes |  | n/a (memory allocator and garbage collector) |
| gc_init | yes |  | n/a (memory allocator and garbage collector) |
| gc_malloc | yes |  | n/a (memory allocator and garbage collector) |
| gc_malloc_atomic | yes |  | n/a (memory allocator and garbage collector) |
| gc_printf | yes |  | n/a (memory allocator and garbage collector) |
| gc_realloc | yes |  | n/a (memory allocator and garbage collector) |
| gcollect | yes |  | n/a (memory allocator and garbage collector) |
| get_current_sp | yes |  | n/a (memory allocator and garbage collector) |
| GetCCField | yes |  | **open** |
| GetToField | yes |  | **open** |
| holdsigs | yes |  | n/a (C library and string helpers) |
| init_hblklist | yes |  | n/a (memory allocator and garbage collector) |
| init_size_map | yes |  | n/a (memory allocator and garbage collector) |
| List_Append | yes |  | **open** |
| List_Copy1 | yes |  | **open** |
| List_Create | yes |  | **open** |
| List_Delete | yes |  | **open** |
| List_Destroy | yes |  | **open** |
| List_EndGenerate | yes |  | **open** |
| List_Equal | yes |  | **open** |
| List_GenerateElements | yes |  | **open** |
| List_GetAllElements | yes |  | **open** |
| List_Insert | yes |  | **open** |
| List_IsEmpty | yes |  | **open** |
| List_Member | yes |  | **open** |
| List_NextGenerate | yes |  | **open** |
| List_Similar1 | yes |  | **open** |
| List_Size | yes |  | **open** |
| main | yes |  | **open** |
| mark | yes |  | n/a (memory allocator and garbage collector) |
| mark_all | yes |  | n/a (memory allocator and garbage collector) |
| mark_regs | yes |  | n/a (memory allocator and garbage collector) |
| mark_roots | yes |  | n/a (memory allocator and garbage collector) |
| new_hblk | yes |  | n/a (memory allocator and garbage collector) |
| OutputBase64Chunk | yes |  | **open** |
| PrintMenuOfFiles | yes |  | **open** |
| put_mark_stack_bottom | yes |  | n/a (memory allocator and garbage collector) |
| Rd_Close | yes |  | **open** |
| Rd_GetCharFromFile | yes |  | **open** |
| Rd_GetCharFromStdin | yes |  | **open** |
| Rd_GetFileDescriptor | yes |  | **open** |
| Rd_GetStringFromFile | yes |  | **open** |
| Rd_GetStringFromStdin | yes |  | **open** |
| Rd_GetStringFromStdinWONL | yes |  | **open** |
| Rd_IsEof | yes |  | **open** |
| Rd_UngetChar | yes |  | **open** |
| Rd_UnGetStringFromFile | yes |  | **open** |
| reclaim | yes |  | n/a (memory allocator and garbage collector) |
| Rope_Append | yes |  | **open** |
| Rope_C2R | yes |  | **open** |
| Rope_Cat | yes |  | **open** |
| Rope_Concat | yes |  | **open** |
| Rope_Copy | yes |  | **open** |
| Rope_Create | yes |  | **open** |
| Rope_Destroy | yes |  | **open** |
| Rope_Empty | yes |  | **open** |
| Rope_Equal | yes |  | **open** |
| Rope_Fetch | yes |  | **open** |
| Rope_Ge | yes |  | **open** |
| Rope_Gt | yes |  | **open** |
| Rope_Indexc | yes |  | **open** |
| Rope_Indexs | yes |  | **open** |
| Rope_Le | yes |  | **open** |
| Rope_Lt | yes |  | **open** |
| Rope_MakeRope | yes |  | **open** |
| Rope_Rest | yes |  | **open** |
| Rope_Rope2Cstring | yes |  | **open** |
| Rope_Similar | yes |  | **open** |
| Rope_Size | yes |  | **open** |
| Rope_Substring | yes |  | **open** |
| save_regs_in_stack | yes |  | n/a (memory allocator and garbage collector) |
| SendMail | yes |  | **open** |
| start | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| sufficient_hb | yes |  | n/a (memory allocator and garbage collector) |
| tl_mark | yes |  | n/a (memory allocator and garbage collector) |
| tl_mark_all | yes |  | n/a (memory allocator and garbage collector) |
| Wr_Close | yes |  | **open** |
| Wr_Flush | yes |  | **open** |
| Wr_GetFileDescriptor | yes |  | **open** |
| Wr_GetIndex | yes |  | **open** |
| Wr_IsEOF | yes |  | **open** |
| Wr_PutCharToFile | yes |  | **open** |
| Wr_PutStringToFile | yes |  | **open** |
| Wr_PutStringToStdout | yes |  | **open** |
| Wr_PutStringToStdoutWONL | yes |  | **open** |
| Wr_SetSeek | yes |  | **open** |
| WriteMIMEBodyFormat | yes |  | **open** |
| WriteRFC822Header | yes |  | **open** |

## MailGV2Unix-gvxdecode: GlobalView mail decoding (SDS 12 only) (15/23)

Drongo: none

| Function | SDS 12 | SDS 14 | Status |
|---|---|---|---|
| char64 | yes |  | **open** |
| CopyData | yes |  | **open** |
| DecodeBase64 | yes |  | **open** |
| etext | yes |  | n/a (memory allocator and garbage collector) |
| FindMessage | yes |  | **open** |
| GetFilename | yes |  | **open** |
| isalnum | yes |  | n/a (C library and string helpers) |
| isalpha | yes |  | n/a (C library and string helpers) |
| isascii | yes |  | n/a (C library and string helpers) |
| iscntrl | yes |  | n/a (C library and string helpers) |
| isdigit | yes |  | n/a (C library and string helpers) |
| isgraph | yes |  | n/a (C library and string helpers) |
| islower | yes |  | n/a (C library and string helpers) |
| isprint | yes |  | n/a (C library and string helpers) |
| ispunct | yes |  | n/a (C library and string helpers) |
| isspace | yes |  | n/a (C library and string helpers) |
| isupper | yes |  | n/a (C library and string helpers) |
| isxdigit | yes |  | n/a (C library and string helpers) |
| main | yes |  | **open** |
| MakeTempFileName | yes |  | **open** |
| ReadHeader | yes |  | **open** |
| start | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| toascii | yes |  | n/a (C library and string helpers) |

## etcxns-xnshelper: XNS helper (SDS 12 only) (51/313)

Drongo: n/a (Drongo has its own transport)

| Function | SDS 12 | SDS 14 | Status |
|---|---|---|---|
| abort | yes |  | **open** |
| access | yes |  | **open** |
| advertise_ch | yes |  | **open** |
| advertise_tr | yes |  | **open** |
| alarm | yes |  | **open** |
| Allocate | yes |  | n/a (memory allocator and garbage collector) |
| asctime | yes |  | **open** |
| atoi | yes |  | **open** |
| authnone_create | yes |  | **open** |
| bcmp | yes |  | **open** |
| bcopy | yes |  | **open** |
| binary_to_decimal_fraction | yes |  | **open** |
| binary_to_decimal_integer | yes |  | **open** |
| bind | yes |  | **open** |
| bindresvport | yes |  | **open** |
| bzero | yes |  | **open** |
| calloc | yes |  | **open** |
| cerror | yes |  | **open** |
| cfree | yes |  | **open** |
| ch_add | yes |  | **open** |
| ch_augment_with_broadcast | yes |  | **open** |
| ch_lookup_addr | yes |  | **open** |
| CH_NameToString | yes |  | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| ch_retrieve_item | yes |  | **open** |
| CH_StringToName | yes |  | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse2_AddGroupProperty | yes |  | **open** |
| Clearinghouse2_AddItemProperty | yes |  | **open** |
| Clearinghouse2_AddMember | yes |  | **open** |
| Clearinghouse2_AddSelf | yes |  | **open** |
| Clearinghouse2_ChangeItem | yes |  | **open** |
| Clearinghouse2_CreateAlias | yes |  | **open** |
| Clearinghouse2_CreateObject | yes |  | **open** |
| Clearinghouse2_DeleteAlias | yes |  | **open** |
| Clearinghouse2_DeleteMember | yes |  | **open** |
| Clearinghouse2_DeleteObject | yes |  | **open** |
| Clearinghouse2_DeleteProperty | yes |  | **open** |
| Clearinghouse2_DeleteSelf | yes |  | **open** |
| Clearinghouse2_IsMember | yes |  | **open** |
| Clearinghouse2_ListAliases | yes |  | **open** |
| Clearinghouse2_ListAliasesOf | yes |  | **open** |
| Clearinghouse2_ListDomain | yes |  | **open** |
| Clearinghouse2_ListDomainServed | yes |  | **open** |
| Clearinghouse2_ListObjects | yes |  | **open** |
| Clearinghouse2_ListOrganizations | yes |  | **open** |
| Clearinghouse2_ListProperties | yes |  | **open** |
| Clearinghouse2_LookupObject | yes |  | **open** |
| Clearinghouse2_RetrieveAddresses | yes |  | **open** |
| Clearinghouse2_RetrieveItem | yes |  | **open** |
| Clearinghouse2_RetrieveMembers | yes |  | **open** |
| clntudp_bufcreate | yes |  | **open** |
| clntudp_create | yes |  | **open** |
| close | yes |  | **open** |
| closelog | yes |  | **open** |
| connect | yes |  | **open** |
| cour_active | yes |  | **open** |
| cour_addr_req | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_bdt_finish | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_bdt_fork | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_begin_passthru | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_begin_passthru_when_idle | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_client_request | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_close_conn | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_del_value | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_end_passthru | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_enter_service | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_establish_conn | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_establish_service | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_get_ret | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_get_value | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_handoff_fork | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_open_fd | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_poll_service | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_quiet | yes |  | **open** |
| cour_quit_service | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_raise | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_register_helper | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_rem_addr_req | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_reset_uid | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_retrieve_item | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_send_call | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_send_call_get_ret | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_send_noproc_return | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_send_return | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_server_countdown | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_set_value | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_special_handoff_fork | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| cour_timer | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| ctime | yes |  | **open** |
| Deallocate | yes |  | n/a (memory allocator and garbage collector) |
| decimal_round | yes |  | **open** |
| double_to_decimal | yes |  | **open** |
| dup | yes |  | **open** |
| dup2 | yes |  | **open** |
| econvert | yes |  | **open** |
| endhostent | yes |  | **open** |
| etext | yes |  | n/a (memory allocator and garbage collector) |
| execl | yes |  | **open** |
| execve | yes |  | **open** |
| exit | yes |  | **open** |
| f_prealloc | yes |  | **open** |
| fclose | yes |  | **open** |
| fcntl | yes |  | **open** |
| fconvert | yes |  | **open** |
| fflush | yes |  | **open** |
| fgets | yes |  | **open** |
| find_auth_servers | yes |  | **open** |
| flock | yes |  | **open** |
| fopen | yes |  | **open** |
| fork | yes |  | **open** |
| fprintf | yes |  | **open** |
| free | yes |  | **open** |
| freopen | yes |  | **open** |
| fstat | yes |  | **open** |
| gconvert | yes |  | **open** |
| gcvt | yes |  | **open** |
| getdomainname | yes |  | **open** |
| getdtablesize | yes |  | **open** |
| getenv | yes |  | **open** |
| geteuid | yes |  | **open** |
| gethostbyaddr | yes |  | **open** |
| gethostbyname | yes |  | **open** |
| gethostent | yes |  | **open** |
| getlocale_ctype | yes |  | **open** |
| getlocale_numeric | yes |  | **open** |
| getmsg | yes |  | **open** |
| getpagesize | yes |  | **open** |
| getpid | yes |  | **open** |
| getsockname | yes |  | **open** |
| gettimeofday | yes |  | **open** |
| gmtime | yes |  | **open** |
| gq_init | yes |  | **open** |
| gq_link | yes |  | **open** |
| gq_lookup | yes |  | **open** |
| gq_new | yes |  | **open** |
| gq_unlink | yes |  | **open** |
| helper_child_handler | yes |  | **open** |
| icour_establish_conn | yes |  | **open** |
| index | yes |  | **open** |
| inet_addr | yes |  | **open** |
| inet_ntoa | yes |  | **open** |
| init_statics | yes |  | **open** |
| ioctl | yes |  | **open** |
| isalnum | yes |  | n/a (C library and string helpers) |
| isalpha | yes |  | n/a (C library and string helpers) |
| isascii | yes |  | n/a (C library and string helpers) |
| isatty | yes |  | **open** |
| iscntrl | yes |  | n/a (C library and string helpers) |
| isdigit | yes |  | n/a (C library and string helpers) |
| isgraph | yes |  | n/a (C library and string helpers) |
| islower | yes |  | n/a (C library and string helpers) |
| isprint | yes |  | n/a (C library and string helpers) |
| ispunct | yes |  | n/a (C library and string helpers) |
| isspace | yes |  | n/a (C library and string helpers) |
| isupper | yes |  | n/a (C library and string helpers) |
| isxdigit | yes |  | n/a (C library and string helpers) |
| kill | yes |  | **open** |
| killpg | yes |  | **open** |
| localdtconv | yes |  | **open** |
| localeconv | yes |  | **open** |
| localtime | yes |  | **open** |
| longjmp | yes |  | **open** |
| lseek | yes |  | **open** |
| main | yes |  | **open** |
| malloc | yes |  | **open** |
| memccpy | yes |  | **open** |
| memchr | yes |  | **open** |
| memcmp | yes |  | **open** |
| memcpy | yes |  | **open** |
| memset | yes |  | **open** |
| mktime | yes |  | **open** |
| mmap | yes |  | **open** |
| munmap | yes |  | **open** |
| offtime | yes |  | **open** |
| open | yes |  | **open** |
| openlocale | yes |  | **open** |
| openlog | yes |  | **open** |
| perror | yes |  | **open** |
| pmap_getport | yes |  | **open** |
| poll | yes |  | **open** |
| printf | yes |  | **open** |
| putmsg | yes |  | **open** |
| qeconvert | yes |  | **open** |
| qfconvert | yes |  | **open** |
| qgconvert | yes |  | **open** |
| quadruple_to_decimal | yes |  | **open** |
| rand | yes |  | **open** |
| read | yes |  | **open** |
| realloc | yes |  | **open** |
| recvfrom | yes |  | **open** |
| rewind | yes |  | **open** |
| sbrk | yes |  | **open** |
| select | yes |  | **open** |
| sendto | yes |  | **open** |
| setbuf | yes |  | **open** |
| sethostent | yes |  | **open** |
| setitimer | yes |  | **open** |
| setjmp | yes |  | **open** |
| setlocale | yes |  | **open** |
| setlogmask | yes |  | **open** |
| setpgrp | yes |  | **open** |
| setsid | yes |  | **open** |
| setspgldr | yes |  | **open** |
| sigblock | yes |  | **open** |
| signal | yes |  | **open** |
| sigpause | yes |  | **open** |
| sigsetmask | yes |  | **open** |
| sigvec | yes |  | **open** |
| sleep | yes |  | **open** |
| socket | yes |  | **open** |
| sprintf | yes |  | **open** |
| srand | yes |  | **open** |
| start | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| start_float | yes |  | **open** |
| str_to_bin | yes |  | n/a (C library and string helpers) |
| strcasecmp | yes |  | **open** |
| strcat | yes |  | **open** |
| strchr | yes |  | **open** |
| strcmp | yes |  | **open** |
| strcpy | yes |  | **open** |
| stricmp | yes |  | **open** |
| strlen | yes |  | **open** |
| strncasecmp | yes |  | **open** |
| strncmp | yes |  | **open** |
| strncpy | yes |  | **open** |
| strnicmp | yes |  | **open** |
| strpbrk | yes |  | **open** |
| strrchr | yes |  | **open** |
| strspn | yes |  | **open** |
| strtok | yes |  | **open** |
| strtol | yes |  | **open** |
| syscall | yes |  | **open** |
| syslog | yes |  | **open** |
| t_accept | yes |  | **open** |
| t_alloc | yes |  | **open** |
| t_bind | yes |  | **open** |
| t_close | yes |  | **open** |
| t_error | yes |  | **open** |
| t_free | yes |  | **open** |
| t_listen | yes |  | **open** |
| t_look | yes |  | **open** |
| t_open | yes |  | **open** |
| t_rcvudata | yes |  | **open** |
| t_rcvuderr | yes |  | **open** |
| t_snddis | yes |  | **open** |
| t_sndudata | yes |  | **open** |
| time | yes |  | **open** |
| timegm | yes |  | **open** |
| timelocal | yes |  | **open** |
| timeoff | yes |  | **open** |
| toascii | yes |  | n/a (C library and string helpers) |
| tolower | yes |  | **open** |
| tr_add | yes |  | **open** |
| tr_from_name_and_uid | yes |  | **open** |
| tzset | yes |  | **open** |
| tzsetwall | yes |  | **open** |
| usingypmap | yes |  | **open** |
| v1prot_dofirst | yes |  | **open** |
| v1prot_donext | yes |  | **open** |
| vfork | yes |  | **open** |
| vsprintf | yes |  | **open** |
| vsyslog | yes |  | **open** |
| wait | yes |  | **open** |
| wait3 | yes |  | **open** |
| wait4 | yes |  | **open** |
| write | yes |  | **open** |
| writev | yes |  | **open** |
| xdr_accepted_reply | yes |  | **open** |
| xdr_bool | yes |  | **open** |
| xdr_bytes | yes |  | **open** |
| xdr_callhdr | yes |  | **open** |
| xdr_char | yes |  | **open** |
| xdr_datum | yes |  | **open** |
| xdr_des_block | yes |  | **open** |
| xdr_enum | yes |  | **open** |
| xdr_free | yes |  | **open** |
| xdr_int | yes |  | **open** |
| xdr_long | yes |  | **open** |
| xdr_netobj | yes |  | **open** |
| xdr_opaque | yes |  | **open** |
| xdr_opaque_auth | yes |  | **open** |
| xdr_pmap | yes |  | **open** |
| xdr_rejected_reply | yes |  | **open** |
| xdr_replymsg | yes |  | **open** |
| xdr_short | yes |  | **open** |
| xdr_string | yes |  | **open** |
| xdr_u_char | yes |  | **open** |
| xdr_u_int | yes |  | **open** |
| xdr_u_long | yes |  | **open** |
| xdr_u_short | yes |  | **open** |
| xdr_union | yes |  | **open** |
| xdr_void | yes |  | **open** |
| xdr_wrapstring | yes |  | **open** |
| xdr_yp_binding | yes |  | **open** |
| xdr_yp_inaddr | yes |  | **open** |
| xdr_ypbind_resp | yes |  | **open** |
| xdr_ypdomain_wrap_string | yes |  | **open** |
| xdr_ypmap_parms | yes |  | **open** |
| xdr_ypmap_wrap_string | yes |  | **open** |
| xdr_ypowner_wrap_string | yes |  | **open** |
| xdr_ypreq_key | yes |  | **open** |
| xdr_ypreq_nokey | yes |  | **open** |
| xdr_ypresp_key_val | yes |  | **open** |
| xdr_ypresp_val | yes |  | **open** |
| xdrmem_create | yes |  | **open** |
| yp_bind | yes |  | **open** |
| yp_first | yes |  | **open** |
| yp_get_default_domain | yes |  | **open** |
| yp_ismapthere | yes |  | **open** |
| yp_match | yes |  | **open** |
| yp_next | yes |  | **open** |
| yp_softbind | yes |  | **open** |
| yp_unbind | yes |  | **open** |
| ypprot_err | yes |  | **open** |

