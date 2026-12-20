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
| main | yes | yes | read (cour_establish_service(10, 5, 5, 24 procedures) then serves; Drongo dispatches Filing 4 and 5 (xns::filing)) |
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
| main | yes | yes | read (cour_establish_service(10, 4, 4, 24 procedures) then serves; Drongo dispatches Filing 4 and 5 (xns::filing)) |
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

## scsx-58adm: Executive (310/318)

Drongo: src/exec

| Function | SDS 12 | SDS 14 | Status |
|---|---|---|---|
| abort | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| access | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| alarm | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| asctime | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| atoi | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| authnone_create | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| bcmp | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| bcopy | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| binary_to_decimal_fraction | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| binary_to_decimal_integer | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| bind | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| bindresvport | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| bzero | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| calloc | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| catclose | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| catgetmsg | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| catgets | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| catopen | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| cerror | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| cfree | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| CharTranslation_Iso_To_Xerox | yes | yes | n/a (ISO 8859-1 / Xerox character set tables read from files for the terminal; Drongo converts with its own tables) |
| CharTranslation_Xerox_To_Iso | yes | yes | n/a (ISO 8859-1 / Xerox character set tables read from files for the terminal; Drongo converts with its own tables) |
| chdir | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| check_valid | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| Cleanup_58adm |  | yes | read (at logoff runs 58del, which clears the user name, password and default organization and domain; Drongo's Executive ends the session the same way (logon state dropped)) |
| clntudp_bufcreate | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| clntudp_create | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| close | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| closedir | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| closelog | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| connect | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| copy_file | yes | yes | checked (Copy (tests folders_move_and_copy_keep_their_contents_and_a_moved_file_keeps_its_id, replace_renews_created_and_a_copy_keeps_created_but_takes_the_next_version)) |
| CR_expand | yes | yes | read |
| ctime | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| decimal_round | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| decimal_to_binary_fraction | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| decimal_to_binary_integer | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| decimal_to_double | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| decimal_to_extended | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| decimal_to_quadruple | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| decimal_to_single | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| decimal_to_unpacked | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| dgettext | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| do_command | yes | yes | read (runs a command: writes the script call, checks the 58adm verification file, runs it through VCS with STATUS5800; "Invalid command table/file" texts. Drongo runs its commands in-process) |
| double_to_decimal | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| dup | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| dup2 | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| econvert | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| edit_value | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| endnetgrent | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| endpwent | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| etext | yes |  | n/a (memory allocator and garbage collector) |
| execl | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| execlp | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| execv | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| execve | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| execvp | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| exit | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| expand_filename | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| f_prealloc | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fclose | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fcntl | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fconvert | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fdopen | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fflush | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fgetc | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fgets | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| file_to_decimal | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fill_array | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| flash_qm | yes | yes | checked ((9ef9afe)) |
| flock | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fopen | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fork | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fprintf | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fprofile | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| fputc | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fputs | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fread | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| free | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| freespace | yes |  | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| freopen | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fscanf | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fseek | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fstat | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| ftell | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fwrite | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| gconvert | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| gcvt | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| get_58adm_permlist | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| get_asyncState | yes | yes | read (Start/Stop Services state from the async state file; Drongo's Start/Stop Service are in-process) |
| get_cksum | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| get_entry | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| get_mtime | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| get_o_veri | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| get_tty | yes | yes | n/a (debug and console printing) |
| get_version | yes | yes | checked (versions: next is highest+1, a given one that exists InsertionError [fileNotUnique], +/- in pathnames (filing::create, pick; test a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two)) |
| getcwd | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| getdents | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| getdomainname | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| getdtablesize | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| getenv | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| geteuid | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| gethome | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| getlocale_ctype | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| getlocale_numeric | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| getnetgrent | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| getpgrp | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| getpid | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| getpwent | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| getpwnam | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| getpwuid | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| getsockname | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| gettext | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| gettimeofday | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| gmtime | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| index | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| init_mode_x | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| init_statics | yes |  | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| initialize | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| innetgr | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| ioctl | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| is_exe | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| isalnum | yes |  | n/a (C library and string helpers) |
| isalpha | yes |  | n/a (C library and string helpers) |
| isascii | yes |  | n/a (C library and string helpers) |
| isatty | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| iscntrl | yes |  | n/a (C library and string helpers) |
| isdigit | yes |  | n/a (C library and string helpers) |
| isgraph | yes |  | n/a (C library and string helpers) |
| islower | yes |  | n/a (C library and string helpers) |
| isprint | yes |  | n/a (C library and string helpers) |
| ispunct | yes |  | n/a (C library and string helpers) |
| isspace | yes |  | n/a (C library and string helpers) |
| isupper | yes |  | n/a (C library and string helpers) |
| isxdigit | yes |  | n/a (C library and string helpers) |
| kill | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| killpg | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| ld_double | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| ld_float | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| ld_int | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| link | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| list_all_commands | yes | yes | checked (help listing (9ef9afe)) |
| list_selected_commands | yes | yes | checked ("No such command available") |
| loadmessages | yes |  | n/a (loads the message catalog (SDS 12)) |
| localdtconv | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| localeconv | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| localtime | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| lookup | yes |  | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| lseek | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| main | yes | yes | read (starts the SDS Executive: message catalogs, trace, registers with VCS, banner "*** XNS Services On Unix ***" with Siemens Nixdorf copyright and Server Name, reads keys (? lists, space and CR complete via grep on the command table), runs each command script; "Executive disconnected." at Quit. Drongo follows the Services Executive (COVERAGE Executive command line)) |
| make_n_veri | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| make_valid_w_APROG | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| mallinfo | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| malloc | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| mallopt | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| memccpy | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| memchr | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| memcpy | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| memset | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| mktime | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| mmap | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| modify_filename | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| munmap | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| offtime | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| open | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| opendir | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| openlocale | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| openlog | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| openmsgfile |  | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| pclose | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| perror | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| pipe | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| pmap_getport | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| popen | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| printf | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| put_n_veri | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| putenv | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| qeconvert | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| qfconvert | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| qgconvert | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| quadruple_to_decimal | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| read | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| readdir | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| realloc | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| recvfrom | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| rewind | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| sbrk | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| scanf | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| select | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| sendto | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| set_mtime | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| setDSwitch | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| setitimer | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| setlocale | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| setlogmask | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| setnetgrent | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| setpwent | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| setpwfile | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| setreuid | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| setuid | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| sigblock | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| signal | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| sigpause | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| sigsetmask | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| sigvec | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| sleep | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| socket | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| SPACE_expand | yes | yes | checked ((9ef9afe)) |
| split_up | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| sprintf | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| sscanf | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| st_double | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| st_double_foreff | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| st_float | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| st_float_foreff | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| st_int | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| start | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| start_58adm | yes | yes | read (starts the SDS Executive: message catalogs, trace, registers with VCS, banner "*** XNS Services On Unix ***" with Siemens Nixdorf copyright and Server Name, reads keys (? lists, space and CR complete via grep on the command table), runs each command script; "Executive disconnected." at Quit. Drongo follows the Services Executive (COVERAGE Executive command line)) |
| start_float | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| stat | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strcat | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strchr | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strcmp | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strcpy | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strcspn | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strlen | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strncat | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strncmp | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strncpy | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strpbrk | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strrchr | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strspn | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strtok | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strtol | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| syscall | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| syslog | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| system | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| TerminationSignalHandler |  | yes | read (SIGTERM/SIGHUP: Cleanup_58adm then "Executive terminated."; Drongo ends a session on the connection's end) |
| termset | yes | yes | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| textdomain | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| time | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| timegm | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| timelocal | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| timeoff | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| toascii | yes |  | n/a (C library and string helpers) |
| tolower | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| trace_argv | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| trace_close | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| trace_open | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| tzset | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| tzsetwall | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| ungetc | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| unlink | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| usingypmap | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| utime | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| utimes | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| v1prot_dofirst | yes |  | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| v1prot_donext | yes |  | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| vcs | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| vcsr | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| vcsu | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| vcsv | yes | yes | n/a (UNIX side of the SDS Executive: permission lists, verification files, VCS script runner, command table files, profile file locking and vi editing, tty modes, trace files, home addresses) |
| vfork | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| vsprintf | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| vsyslog | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| wait | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| wait4 | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| waitpid | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| write | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| writev | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_accepted_reply | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_bool | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_bytes | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_callhdr | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_char | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_datum | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_des_block | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_enum | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_free | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_int | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_long | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_netobj | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_opaque | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_opaque_auth | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_pmap | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_rejected_reply | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_replymsg | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_short | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_string | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_u_char | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_u_int | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_u_long | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_u_short | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_union | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_void | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_wrapstring | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_yp_binding | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_yp_inaddr | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_ypbind_resp | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_ypdomain_wrap_string | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_ypmap_parms | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_ypmap_wrap_string | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_ypowner_wrap_string | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_ypreq_key | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_ypreq_nokey | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_ypresp_key_val | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_ypresp_val | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdrmem_create | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| XNSMatch | yes | yes | read (case-insensitive pattern match: * any run, # any one character, ' quotes the next; nothing in 58adm calls it) |
| yp_bind | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| yp_first | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| yp_get_default_domain | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| yp_ismapthere | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| yp_match | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| yp_next | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| yp_softbind | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| yp_unbind | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| ypprot_err | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |

## sdsbase-init_genesis: Genesis (18/29)

Drongo: src/genesis.rs

| Function | SDS 12 | SDS 14 | Status |
|---|---|---|---|
| a2i | yes | yes | n/a (/dev/xr driver ioctl helpers and hex/decimal conversion) |
| activateinr | yes | yes | read (learns the network number from an internetwork router through the /dev/xr driver (xr_is_inr, xr_rtr_precharge = a routing information request, then xr_network; routing allowed while it asks) and sets it in /dev/xr; Drongo takes the network number at genesis and routes itself (no router to ask)) |
| etext | yes |  | n/a (memory allocator and garbage collector) |
| fx_init_net | yes | yes | read (learns the network number from an internetwork router through the /dev/xr driver (xr_is_inr, xr_rtr_precharge = a routing information request, then xr_network; routing allowed while it asks) and sets it in /dev/xr; Drongo takes the network number at genesis and routes itself (no router to ask)) |
| get_genesis_filename |  | yes | read (init_genesis [-r|-v] [SDS_TOPDIR]: makes $SDS_TOPDIR/system, writes or checks the Genesis file ([Genesis] IsGenesis, NetworkNumber in hex H) owned by xwssysu, -r removes it, -v shows it; Drongo keeps genesis in its prefix (genesis::done) and asks the network number) |
| get_system_dir |  | yes | read (init_genesis [-r|-v] [SDS_TOPDIR]: makes $SDS_TOPDIR/system, writes or checks the Genesis file ([Genesis] IsGenesis, NetworkNumber in hex H) owned by xwssysu, -r removes it, -v shows it; Drongo keeps genesis in its prefix (genesis::done) and asks the network number) |
| getnetworkid | yes | yes | read (learns the network number from an internetwork router through the /dev/xr driver (xr_is_inr, xr_rtr_precharge = a routing information request, then xr_network; routing allowed while it asks) and sets it in /dev/xr; Drongo takes the network number at genesis and routes itself (no router to ask)) |
| hex_digit | yes | yes | n/a (/dev/xr driver ioctl helpers and hex/decimal conversion) |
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
| main | yes | yes | read (init_genesis [-r|-v] [SDS_TOPDIR]: makes $SDS_TOPDIR/system, writes or checks the Genesis file ([Genesis] IsGenesis, NetworkNumber in hex H) owned by xwssysu, -r removes it, -v shows it; Drongo keeps genesis in its prefix (genesis::done) and asks the network number) |
| rm_file | yes | yes | read (init_genesis [-r|-v] [SDS_TOPDIR]: makes $SDS_TOPDIR/system, writes or checks the Genesis file ([Genesis] IsGenesis, NetworkNumber in hex H) owned by xwssysu, -r removes it, -v shows it; Drongo keeps genesis in its prefix (genesis::done) and asks the network number) |
| setnetworkid | yes | yes | read (learns the network number from an internetwork router through the /dev/xr driver (xr_is_inr, xr_rtr_precharge = a routing information request, then xr_network; routing allowed while it asks) and sets it in /dev/xr; Drongo takes the network number at genesis and routes itself (no router to ask)) |
| start | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| toascii | yes |  | n/a (C library and string helpers) |
| usage | yes | yes | read (init_genesis [-r|-v] [SDS_TOPDIR]: makes $SDS_TOPDIR/system, writes or checks the Genesis file ([Genesis] IsGenesis, NetworkNumber in hex H) owned by xwssysu, -r removes it, -v shows it; Drongo keeps genesis in its prefix (genesis::done) and asks the network number) |
| verify_dir | yes | yes | read (init_genesis [-r|-v] [SDS_TOPDIR]: makes $SDS_TOPDIR/system, writes or checks the Genesis file ([Genesis] IsGenesis, NetworkNumber in hex H) owned by xwssysu, -r removes it, -v shows it; Drongo keeps genesis in its prefix (genesis::done) and asks the network number) |
| view_file | yes | yes | read (init_genesis [-r|-v] [SDS_TOPDIR]: makes $SDS_TOPDIR/system, writes or checks the Genesis file ([Genesis] IsGenesis, NetworkNumber in hex H) owned by xwssysu, -r removes it, -v shows it; Drongo keeps genesis in its prefix (genesis::done) and asks the network number) |

## MailGV2Unix-gvxsend: GlobalView mail to Unix (SDS 12 only) (101/111)

Drongo: none

| Function | SDS 12 | SDS 14 | Status |
|---|---|---|---|
| add_hblklist | yes |  | n/a (memory allocator and garbage collector) |
| allocaobj | yes |  | n/a (memory allocator and garbage collector) |
| allochblk | yes |  | n/a (memory allocator and garbage collector) |
| allocobj | yes |  | n/a (memory allocator and garbage collector) |
| CopyNode | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| CreateMenuList | yes |  | read (UNIX user tool: picks a file (a GlobalView object moved to UNIX) from a menu, asks To and Cc, writes a MIME mail (X-Gvdoc: NSInterop, Multipart/mixed, boundary "boundary data 1", an instructions text part, then Application/X-NSFormat in base64) and sends it with /usr/lib/sendmail -t. No XNS service: Drongo has no Internet mail gateway) |
| del_hblklist | yes |  | n/a (memory allocator and garbage collector) |
| EncodeBase64 | yes |  | read (UNIX user tool: picks a file (a GlobalView object moved to UNIX) from a menu, asks To and Cc, writes a MIME mail (X-Gvdoc: NSInterop, Multipart/mixed, boundary "boundary data 1", an instructions text part, then Application/X-NSFormat in base64) and sends it with /usr/lib/sendmail -t. No XNS service: Drongo has no Internet mail gateway) |
| EqualProc | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| etext | yes |  | n/a (memory allocator and garbage collector) |
| expand_hp | yes |  | n/a (memory allocator and garbage collector) |
| FileStream_CreateUpdate | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| FileStream_LockFileRead | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| FileStream_LockFileWrite | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| FileStream_OpenAppend | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| FileStream_OpenRead | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| FileStream_OpenUpdate | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| FileStream_OpenWrite | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| FileStream_RemoveFile | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| FileStream_RenameFile | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| FileStream_UnlockFileRead | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| FileStream_UnlockFileWrite | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| freehblk | yes |  | n/a (memory allocator and garbage collector) |
| gc_free | yes |  | n/a (memory allocator and garbage collector) |
| gc_init | yes |  | n/a (memory allocator and garbage collector) |
| gc_malloc | yes |  | n/a (memory allocator and garbage collector) |
| gc_malloc_atomic | yes |  | n/a (memory allocator and garbage collector) |
| gc_printf | yes |  | n/a (memory allocator and garbage collector) |
| gc_realloc | yes |  | n/a (memory allocator and garbage collector) |
| gcollect | yes |  | n/a (memory allocator and garbage collector) |
| get_current_sp | yes |  | n/a (memory allocator and garbage collector) |
| GetCCField | yes |  | read (UNIX user tool: picks a file (a GlobalView object moved to UNIX) from a menu, asks To and Cc, writes a MIME mail (X-Gvdoc: NSInterop, Multipart/mixed, boundary "boundary data 1", an instructions text part, then Application/X-NSFormat in base64) and sends it with /usr/lib/sendmail -t. No XNS service: Drongo has no Internet mail gateway) |
| GetToField | yes |  | read (UNIX user tool: picks a file (a GlobalView object moved to UNIX) from a menu, asks To and Cc, writes a MIME mail (X-Gvdoc: NSInterop, Multipart/mixed, boundary "boundary data 1", an instructions text part, then Application/X-NSFormat in base64) and sends it with /usr/lib/sendmail -t. No XNS service: Drongo has no Internet mail gateway) |
| holdsigs | yes |  | n/a (C library and string helpers) |
| init_hblklist | yes |  | n/a (memory allocator and garbage collector) |
| init_size_map | yes |  | n/a (memory allocator and garbage collector) |
| List_Append | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| List_Copy1 | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| List_Create | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| List_Delete | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| List_Destroy | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| List_EndGenerate | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| List_Equal | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| List_GenerateElements | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| List_GetAllElements | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| List_Insert | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| List_IsEmpty | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| List_Member | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| List_NextGenerate | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| List_Similar1 | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| List_Size | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| main | yes |  | read (UNIX user tool: picks a file (a GlobalView object moved to UNIX) from a menu, asks To and Cc, writes a MIME mail (X-Gvdoc: NSInterop, Multipart/mixed, boundary "boundary data 1", an instructions text part, then Application/X-NSFormat in base64) and sends it with /usr/lib/sendmail -t. No XNS service: Drongo has no Internet mail gateway) |
| mark | yes |  | n/a (memory allocator and garbage collector) |
| mark_all | yes |  | n/a (memory allocator and garbage collector) |
| mark_regs | yes |  | n/a (memory allocator and garbage collector) |
| mark_roots | yes |  | n/a (memory allocator and garbage collector) |
| new_hblk | yes |  | n/a (memory allocator and garbage collector) |
| OutputBase64Chunk | yes |  | read (UNIX user tool: picks a file (a GlobalView object moved to UNIX) from a menu, asks To and Cc, writes a MIME mail (X-Gvdoc: NSInterop, Multipart/mixed, boundary "boundary data 1", an instructions text part, then Application/X-NSFormat in base64) and sends it with /usr/lib/sendmail -t. No XNS service: Drongo has no Internet mail gateway) |
| PrintMenuOfFiles | yes |  | read (UNIX user tool: picks a file (a GlobalView object moved to UNIX) from a menu, asks To and Cc, writes a MIME mail (X-Gvdoc: NSInterop, Multipart/mixed, boundary "boundary data 1", an instructions text part, then Application/X-NSFormat in base64) and sends it with /usr/lib/sendmail -t. No XNS service: Drongo has no Internet mail gateway) |
| put_mark_stack_bottom | yes |  | n/a (memory allocator and garbage collector) |
| Rd_Close | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rd_GetCharFromFile | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rd_GetCharFromStdin | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rd_GetFileDescriptor | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rd_GetStringFromFile | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rd_GetStringFromStdin | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rd_GetStringFromStdinWONL | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rd_IsEof | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rd_UngetChar | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rd_UnGetStringFromFile | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| reclaim | yes |  | n/a (memory allocator and garbage collector) |
| Rope_Append | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rope_C2R | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rope_Cat | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rope_Concat | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rope_Copy | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rope_Create | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rope_Destroy | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rope_Empty | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rope_Equal | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rope_Fetch | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rope_Ge | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rope_Gt | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rope_Indexc | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rope_Indexs | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rope_Le | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rope_Lt | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rope_MakeRope | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rope_Rest | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rope_Rope2Cstring | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rope_Similar | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rope_Size | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Rope_Substring | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| save_regs_in_stack | yes |  | n/a (memory allocator and garbage collector) |
| SendMail | yes |  | read (UNIX user tool: picks a file (a GlobalView object moved to UNIX) from a menu, asks To and Cc, writes a MIME mail (X-Gvdoc: NSInterop, Multipart/mixed, boundary "boundary data 1", an instructions text part, then Application/X-NSFormat in base64) and sends it with /usr/lib/sendmail -t. No XNS service: Drongo has no Internet mail gateway) |
| start | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| sufficient_hb | yes |  | n/a (memory allocator and garbage collector) |
| tl_mark | yes |  | n/a (memory allocator and garbage collector) |
| tl_mark_all | yes |  | n/a (memory allocator and garbage collector) |
| Wr_Close | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Wr_Flush | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Wr_GetFileDescriptor | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Wr_GetIndex | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Wr_IsEOF | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Wr_PutCharToFile | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Wr_PutStringToFile | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Wr_PutStringToStdout | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Wr_PutStringToStdoutWONL | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| Wr_SetSeek | yes |  | n/a (gvxsend's support library (ropes, lists, readers, writers, file streams)) |
| WriteMIMEBodyFormat | yes |  | read (UNIX user tool: picks a file (a GlobalView object moved to UNIX) from a menu, asks To and Cc, writes a MIME mail (X-Gvdoc: NSInterop, Multipart/mixed, boundary "boundary data 1", an instructions text part, then Application/X-NSFormat in base64) and sends it with /usr/lib/sendmail -t. No XNS service: Drongo has no Internet mail gateway) |
| WriteRFC822Header | yes |  | read (UNIX user tool: picks a file (a GlobalView object moved to UNIX) from a menu, asks To and Cc, writes a MIME mail (X-Gvdoc: NSInterop, Multipart/mixed, boundary "boundary data 1", an instructions text part, then Application/X-NSFormat in base64) and sends it with /usr/lib/sendmail -t. No XNS service: Drongo has no Internet mail gateway) |

## MailGV2Unix-gvxdecode: GlobalView mail decoding (SDS 12 only) (15/23)

Drongo: none

| Function | SDS 12 | SDS 14 | Status |
|---|---|---|---|
| char64 | yes |  | read (UNIX user tool: finds the first message (From ), checks Subject and X-Gvdoc and the boundary ("File does not contain an encoded GV Document."), decodes the base64 part into a file in $HOME (name.NNNN if taken). No XNS service: Drongo has no Internet mail gateway) |
| CopyData | yes |  | read (UNIX user tool: finds the first message (From ), checks Subject and X-Gvdoc and the boundary ("File does not contain an encoded GV Document."), decodes the base64 part into a file in $HOME (name.NNNN if taken). No XNS service: Drongo has no Internet mail gateway) |
| DecodeBase64 | yes |  | read (UNIX user tool: finds the first message (From ), checks Subject and X-Gvdoc and the boundary ("File does not contain an encoded GV Document."), decodes the base64 part into a file in $HOME (name.NNNN if taken). No XNS service: Drongo has no Internet mail gateway) |
| etext | yes |  | n/a (memory allocator and garbage collector) |
| FindMessage | yes |  | read (UNIX user tool: finds the first message (From ), checks Subject and X-Gvdoc and the boundary ("File does not contain an encoded GV Document."), decodes the base64 part into a file in $HOME (name.NNNN if taken). No XNS service: Drongo has no Internet mail gateway) |
| GetFilename | yes |  | read (UNIX user tool: finds the first message (From ), checks Subject and X-Gvdoc and the boundary ("File does not contain an encoded GV Document."), decodes the base64 part into a file in $HOME (name.NNNN if taken). No XNS service: Drongo has no Internet mail gateway) |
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
| main | yes |  | read (UNIX user tool: finds the first message (From ), checks Subject and X-Gvdoc and the boundary ("File does not contain an encoded GV Document."), decodes the base64 part into a file in $HOME (name.NNNN if taken). No XNS service: Drongo has no Internet mail gateway) |
| MakeTempFileName | yes |  | read (UNIX user tool: finds the first message (From ), checks Subject and X-Gvdoc and the boundary ("File does not contain an encoded GV Document."), decodes the base64 part into a file in $HOME (name.NNNN if taken). No XNS service: Drongo has no Internet mail gateway) |
| ReadHeader | yes |  | read (UNIX user tool: finds the first message (From ), checks Subject and X-Gvdoc and the boundary ("File does not contain an encoded GV Document."), decodes the base64 part into a file in $HOME (name.NNNN if taken). No XNS service: Drongo has no Internet mail gateway) |
| start | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| toascii | yes |  | n/a (C library and string helpers) |

## etcxns-xnshelper: XNS helper (SDS 12 only) (303/313)

Drongo: n/a (Drongo has its own transport)

| Function | SDS 12 | SDS 14 | Status |
|---|---|---|---|
| abort | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| access | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| advertise_ch | yes |  | read (SDS 12 UNIX-side XNS name helper: registers Courier helpers and listeners (xs, tcp), finds Clearinghouse and Authentication servers by expanding ring broadcast (PEX on sockets 20 and 21, program 2 and 14 version 2, procedure 0, rising radius), caches them and answers name-to-address lookups. A client: Drongo answers those broadcasts (test the_expanding_ring_broadcast_finds_this_server)) |
| advertise_tr | yes |  | read (SDS 12 UNIX-side XNS name helper: registers Courier helpers and listeners (xs, tcp), finds Clearinghouse and Authentication servers by expanding ring broadcast (PEX on sockets 20 and 21, program 2 and 14 version 2, procedure 0, rising radius), caches them and answers name-to-address lookups. A client: Drongo answers those broadcasts (test the_expanding_ring_broadcast_finds_this_server)) |
| alarm | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| Allocate | yes |  | n/a (memory allocator and garbage collector) |
| asctime | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| atoi | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| authnone_create | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| bcmp | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| bcopy | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| binary_to_decimal_fraction | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| binary_to_decimal_integer | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| bind | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| bindresvport | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| bzero | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| calloc | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| cerror | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| cfree | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| ch_add | yes |  | read (SDS 12 UNIX-side XNS name helper: registers Courier helpers and listeners (xs, tcp), finds Clearinghouse and Authentication servers by expanding ring broadcast (PEX on sockets 20 and 21, program 2 and 14 version 2, procedure 0, rising radius), caches them and answers name-to-address lookups. A client: Drongo answers those broadcasts (test the_expanding_ring_broadcast_finds_this_server)) |
| ch_augment_with_broadcast | yes |  | read (SDS 12 UNIX-side XNS name helper: registers Courier helpers and listeners (xs, tcp), finds Clearinghouse and Authentication servers by expanding ring broadcast (PEX on sockets 20 and 21, program 2 and 14 version 2, procedure 0, rising radius), caches them and answers name-to-address lookups. A client: Drongo answers those broadcasts (test the_expanding_ring_broadcast_finds_this_server)) |
| ch_lookup_addr | yes |  | read (SDS 12 UNIX-side XNS name helper: registers Courier helpers and listeners (xs, tcp), finds Clearinghouse and Authentication servers by expanding ring broadcast (PEX on sockets 20 and 21, program 2 and 14 version 2, procedure 0, rising radius), caches them and answers name-to-address lookups. A client: Drongo answers those broadcasts (test the_expanding_ring_broadcast_finds_this_server)) |
| CH_NameToString | yes |  | checked (value encodings (filing::attributes; tests each_attribute_globalview_lists_decodes_as_exactly_its_filing_type, access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way)) |
| ch_retrieve_item | yes |  | read (SDS 12 UNIX-side XNS name helper: registers Courier helpers and listeners (xs, tcp), finds Clearinghouse and Authentication servers by expanding ring broadcast (PEX on sockets 20 and 21, program 2 and 14 version 2, procedure 0, rising radius), caches them and answers name-to-address lookups. A client: Drongo answers those broadcasts (test the_expanding_ring_broadcast_finds_this_server)) |
| CH_StringToName | yes |  | n/a (Clearinghouse client and its caches; Drongo asks its own Clearinghouse in-process) |
| Clearinghouse2_AddGroupProperty | yes |  | n/a (Clearinghouse 2 client stubs (xnshelper calls servers; Drongo serves Clearinghouse 2 and 3)) |
| Clearinghouse2_AddItemProperty | yes |  | n/a (Clearinghouse 2 client stubs (xnshelper calls servers; Drongo serves Clearinghouse 2 and 3)) |
| Clearinghouse2_AddMember | yes |  | n/a (Clearinghouse 2 client stubs (xnshelper calls servers; Drongo serves Clearinghouse 2 and 3)) |
| Clearinghouse2_AddSelf | yes |  | n/a (Clearinghouse 2 client stubs (xnshelper calls servers; Drongo serves Clearinghouse 2 and 3)) |
| Clearinghouse2_ChangeItem | yes |  | n/a (Clearinghouse 2 client stubs (xnshelper calls servers; Drongo serves Clearinghouse 2 and 3)) |
| Clearinghouse2_CreateAlias | yes |  | n/a (Clearinghouse 2 client stubs (xnshelper calls servers; Drongo serves Clearinghouse 2 and 3)) |
| Clearinghouse2_CreateObject | yes |  | n/a (Clearinghouse 2 client stubs (xnshelper calls servers; Drongo serves Clearinghouse 2 and 3)) |
| Clearinghouse2_DeleteAlias | yes |  | n/a (Clearinghouse 2 client stubs (xnshelper calls servers; Drongo serves Clearinghouse 2 and 3)) |
| Clearinghouse2_DeleteMember | yes |  | n/a (Clearinghouse 2 client stubs (xnshelper calls servers; Drongo serves Clearinghouse 2 and 3)) |
| Clearinghouse2_DeleteObject | yes |  | n/a (Clearinghouse 2 client stubs (xnshelper calls servers; Drongo serves Clearinghouse 2 and 3)) |
| Clearinghouse2_DeleteProperty | yes |  | n/a (Clearinghouse 2 client stubs (xnshelper calls servers; Drongo serves Clearinghouse 2 and 3)) |
| Clearinghouse2_DeleteSelf | yes |  | n/a (Clearinghouse 2 client stubs (xnshelper calls servers; Drongo serves Clearinghouse 2 and 3)) |
| Clearinghouse2_IsMember | yes |  | n/a (Clearinghouse 2 client stubs (xnshelper calls servers; Drongo serves Clearinghouse 2 and 3)) |
| Clearinghouse2_ListAliases | yes |  | n/a (Clearinghouse 2 client stubs (xnshelper calls servers; Drongo serves Clearinghouse 2 and 3)) |
| Clearinghouse2_ListAliasesOf | yes |  | n/a (Clearinghouse 2 client stubs (xnshelper calls servers; Drongo serves Clearinghouse 2 and 3)) |
| Clearinghouse2_ListDomain | yes |  | n/a (Clearinghouse 2 client stubs (xnshelper calls servers; Drongo serves Clearinghouse 2 and 3)) |
| Clearinghouse2_ListDomainServed | yes |  | n/a (Clearinghouse 2 client stubs (xnshelper calls servers; Drongo serves Clearinghouse 2 and 3)) |
| Clearinghouse2_ListObjects | yes |  | n/a (Clearinghouse 2 client stubs (xnshelper calls servers; Drongo serves Clearinghouse 2 and 3)) |
| Clearinghouse2_ListOrganizations | yes |  | n/a (Clearinghouse 2 client stubs (xnshelper calls servers; Drongo serves Clearinghouse 2 and 3)) |
| Clearinghouse2_ListProperties | yes |  | n/a (Clearinghouse 2 client stubs (xnshelper calls servers; Drongo serves Clearinghouse 2 and 3)) |
| Clearinghouse2_LookupObject | yes |  | n/a (Clearinghouse 2 client stubs (xnshelper calls servers; Drongo serves Clearinghouse 2 and 3)) |
| Clearinghouse2_RetrieveAddresses | yes |  | n/a (Clearinghouse 2 client stubs (xnshelper calls servers; Drongo serves Clearinghouse 2 and 3)) |
| Clearinghouse2_RetrieveItem | yes |  | n/a (Clearinghouse 2 client stubs (xnshelper calls servers; Drongo serves Clearinghouse 2 and 3)) |
| Clearinghouse2_RetrieveMembers | yes |  | n/a (Clearinghouse 2 client stubs (xnshelper calls servers; Drongo serves Clearinghouse 2 and 3)) |
| clntudp_bufcreate | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| clntudp_create | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| close | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| closelog | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| connect | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| cour_active | yes |  | n/a (helper process and queue plumbing, Courier transport registration (UNIX)) |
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
| cour_quiet | yes |  | n/a (helper process and queue plumbing, Courier transport registration (UNIX)) |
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
| ctime | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| Deallocate | yes |  | n/a (memory allocator and garbage collector) |
| decimal_round | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| double_to_decimal | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| dup | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| dup2 | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| econvert | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| endhostent | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| etext | yes |  | n/a (memory allocator and garbage collector) |
| execl | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| execve | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| exit | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| f_prealloc | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fclose | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fcntl | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fconvert | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fflush | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fgets | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| find_auth_servers | yes |  | read (SDS 12 UNIX-side XNS name helper: registers Courier helpers and listeners (xs, tcp), finds Clearinghouse and Authentication servers by expanding ring broadcast (PEX on sockets 20 and 21, program 2 and 14 version 2, procedure 0, rising radius), caches them and answers name-to-address lookups. A client: Drongo answers those broadcasts (test the_expanding_ring_broadcast_finds_this_server)) |
| flock | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fopen | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fork | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fprintf | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| free | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| freopen | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| fstat | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| gconvert | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| gcvt | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| getdomainname | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| getdtablesize | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| getenv | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| geteuid | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| gethostbyaddr | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| gethostbyname | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| gethostent | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| getlocale_ctype | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| getlocale_numeric | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| getmsg | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| getpagesize | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| getpid | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| getsockname | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| gettimeofday | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| gmtime | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| gq_init | yes |  | n/a (helper process and queue plumbing, Courier transport registration (UNIX)) |
| gq_link | yes |  | n/a (helper process and queue plumbing, Courier transport registration (UNIX)) |
| gq_lookup | yes |  | n/a (helper process and queue plumbing, Courier transport registration (UNIX)) |
| gq_new | yes |  | n/a (helper process and queue plumbing, Courier transport registration (UNIX)) |
| gq_unlink | yes |  | n/a (helper process and queue plumbing, Courier transport registration (UNIX)) |
| helper_child_handler | yes |  | n/a (helper process and queue plumbing, Courier transport registration (UNIX)) |
| icour_establish_conn | yes |  | n/a (helper process and queue plumbing, Courier transport registration (UNIX)) |
| index | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| inet_addr | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| inet_ntoa | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| init_statics | yes |  | n/a (helper process and queue plumbing, Courier transport registration (UNIX)) |
| ioctl | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| isalnum | yes |  | n/a (C library and string helpers) |
| isalpha | yes |  | n/a (C library and string helpers) |
| isascii | yes |  | n/a (C library and string helpers) |
| isatty | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| iscntrl | yes |  | n/a (C library and string helpers) |
| isdigit | yes |  | n/a (C library and string helpers) |
| isgraph | yes |  | n/a (C library and string helpers) |
| islower | yes |  | n/a (C library and string helpers) |
| isprint | yes |  | n/a (C library and string helpers) |
| ispunct | yes |  | n/a (C library and string helpers) |
| isspace | yes |  | n/a (C library and string helpers) |
| isupper | yes |  | n/a (C library and string helpers) |
| isxdigit | yes |  | n/a (C library and string helpers) |
| kill | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| killpg | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| localdtconv | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| localeconv | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| localtime | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| longjmp | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| lseek | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| main | yes |  | read (SDS 12 UNIX-side XNS name helper: registers Courier helpers and listeners (xs, tcp), finds Clearinghouse and Authentication servers by expanding ring broadcast (PEX on sockets 20 and 21, program 2 and 14 version 2, procedure 0, rising radius), caches them and answers name-to-address lookups. A client: Drongo answers those broadcasts (test the_expanding_ring_broadcast_finds_this_server)) |
| malloc | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| memccpy | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| memchr | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| memcmp | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| memcpy | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| memset | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| mktime | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| mmap | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| munmap | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| offtime | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| open | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| openlocale | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| openlog | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| perror | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| pmap_getport | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| poll | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| printf | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| putmsg | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| qeconvert | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| qfconvert | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| qgconvert | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| quadruple_to_decimal | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| rand | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| read | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| realloc | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| recvfrom | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| rewind | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| sbrk | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| select | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| sendto | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| setbuf | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| sethostent | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| setitimer | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| setjmp | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| setlocale | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| setlogmask | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| setpgrp | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| setsid | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| setspgldr | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| sigblock | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| signal | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| sigpause | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| sigsetmask | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| sigvec | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| sleep | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| socket | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| sprintf | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| srand | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| start | yes |  | n/a (Courier runtime, bulk data plumbing and dispatch (Drongo: xns::courier)) |
| start_float | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| str_to_bin | yes |  | n/a (C library and string helpers) |
| strcasecmp | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strcat | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strchr | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strcmp | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strcpy | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| stricmp | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strlen | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strncasecmp | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strncmp | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strncpy | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strnicmp | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strpbrk | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strrchr | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strspn | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strtok | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| strtol | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| syscall | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| syslog | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| t_accept | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| t_alloc | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| t_bind | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| t_close | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| t_error | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| t_free | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| t_listen | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| t_look | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| t_open | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| t_rcvudata | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| t_rcvuderr | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| t_snddis | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| t_sndudata | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| time | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| timegm | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| timelocal | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| timeoff | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| toascii | yes |  | n/a (C library and string helpers) |
| tolower | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| tr_add | yes |  | read (SDS 12 UNIX-side XNS name helper: registers Courier helpers and listeners (xs, tcp), finds Clearinghouse and Authentication servers by expanding ring broadcast (PEX on sockets 20 and 21, program 2 and 14 version 2, procedure 0, rising radius), caches them and answers name-to-address lookups. A client: Drongo answers those broadcasts (test the_expanding_ring_broadcast_finds_this_server)) |
| tr_from_name_and_uid | yes |  | read (SDS 12 UNIX-side XNS name helper: registers Courier helpers and listeners (xs, tcp), finds Clearinghouse and Authentication servers by expanding ring broadcast (PEX on sockets 20 and 21, program 2 and 14 version 2, procedure 0, rising radius), caches them and answers name-to-address lookups. A client: Drongo answers those broadcasts (test the_expanding_ring_broadcast_finds_this_server)) |
| tzset | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| tzsetwall | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| usingypmap | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| v1prot_dofirst | yes |  | n/a (helper process and queue plumbing, Courier transport registration (UNIX)) |
| v1prot_donext | yes |  | n/a (helper process and queue plumbing, Courier transport registration (UNIX)) |
| vfork | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| vsprintf | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| vsyslog | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| wait | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| wait3 | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| wait4 | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| write | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| writev | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_accepted_reply | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_bool | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_bytes | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_callhdr | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_char | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_datum | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_des_block | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_enum | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_free | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_int | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_long | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_netobj | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_opaque | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_opaque_auth | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_pmap | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_rejected_reply | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_replymsg | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_short | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_string | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_u_char | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_u_int | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_u_long | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_u_short | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_union | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_void | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_wrapstring | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_yp_binding | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_yp_inaddr | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_ypbind_resp | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_ypdomain_wrap_string | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_ypmap_parms | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_ypmap_wrap_string | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_ypowner_wrap_string | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_ypreq_key | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_ypreq_nokey | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_ypresp_key_val | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdr_ypresp_val | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| xdrmem_create | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| yp_bind | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| yp_first | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| yp_get_default_domain | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| yp_ismapthere | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| yp_match | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| yp_next | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| yp_softbind | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| yp_unbind | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |
| ypprot_err | yes |  | n/a (C library, Sun RPC, NIS or TLI (linked into the SDS 12 SunOS program)) |

