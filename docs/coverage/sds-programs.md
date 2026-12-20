# SDS 12 and SDS 14 programs

Every behaviour function of the SDS programs (the generated Courier marshalling, allocators and debug printers left out), with whether SDS 12 (GVX 1.0, SunOS a.out, read through `tools/aout2elf.py`) and SDS 14 (GVX 2.1, Solaris ELF) have it, the Drongo code that answers for it, and its status. Written by `tools/coverage-inventory.py`; statuses from `docs/coverage/status.tsv`.

## fileservice-p10.v5: Filing 5 server (51/1092)

Drongo: src/xns/filing

| Function | SDS 12 | SDS 14 | Status |
|---|---|---|---|
| AccelFileName | yes | yes | **open** |
| AccessListToAttr | yes | yes | **open** |
| AccessListToAttr4 | yes | yes | **open** |
| AccessListToAttr5 | yes | yes | **open** |
| AcquireExclusiveImplicitLock | yes | yes | **open** |
| AcquireSharedImplicitLock | yes | yes | **open** |
| add_attr_seq_in_sequence | yes | yes | **open** |
| Add_DBS_SecondaryProperty | yes | yes | **open** |
| add_hblklist | yes |  | **open** |
| Add_SecondaryProperty |  | yes | **open** |
| AddAccelTable | yes | yes | **open** |
| AddAllExtAttributes | yes | yes | **open** |
| AddAttrInSequence | yes | yes | **open** |
| addAttrSeqInPreallocSequence | yes | yes | **open** |
| AddAttrToAttrRecord | yes | yes | **open** |
| AddEntryChangeAttr | yes | yes | **open** |
| AddEntryCopy | yes | yes | **open** |
| AddEntryCreate | yes | yes | **open** |
| AddEntryDelete | yes | yes | **open** |
| AddEntryDeserialize | yes | yes | **open** |
| AddEntryInAccelTable | yes | yes | **open** |
| AddEntryInTable | yes | yes | **open** |
| AddEntryInternal | yes | yes | **open** |
| AddEntryMove | yes | yes | **open** |
| AddEntryRename | yes | yes | **open** |
| AddEntryStore | yes | yes | **open** |
| AddFileInAccelTable | yes | yes | **open** |
| AddGroupPropertyID | yes | yes | **open** |
| AddMember | yes | yes | **open** |
| AddRandomDiscrAttribute | yes | yes | **open** |
| affiche | yes |  | **open** |
| AllFilesUnique | yes | yes | **open** |
| alloc_context | yes | yes | **open** |
| alloc_file_handle | yes | yes | **open** |
| alloc_file_handle0 | yes | yes | **open** |
| alloc_internal_file_handle | yes | yes | **open** |
| allocaobj | yes |  | **open** |
| Allocate | yes | yes | **open** |
| Allocate_Sequence_of_Unspecified | yes | yes | **open** |
| AllocateFilterNode | yes | yes | **open** |
| AllocateSTNode | yes | yes | **open** |
| allochblk | yes |  | **open** |
| allocobj | yes |  | **open** |
| AreSimpleCredentialsValid | yes | yes | **open** |
| ASCIItoInteger | yes | yes | **open** |
| AssignNewPositionsForDir | yes | yes | **open** |
| AssignNewPositionsForTable | yes | yes | **open** |
| ATH_BUILD_KEY |  | yes | **open** |
| ATH_DECRYPT_CBCC |  | yes | **open** |
| ATH_ENCRYPT_CBCC |  | yes | **open** |
| ATH_ENCRYPT_ECB |  | yes | **open** |
| ATH_SET_ODD_PARITY |  | yes | **open** |
| atoib |  | yes | **open** |
| AttrDirAccess | yes | yes | **open** |
| AttrDirName | yes | yes | **open** |
| AttrFileAccess | yes | yes | **open** |
| AttrFileName | yes | yes | **open** |
| attribute_file_p | yes | yes | n/a (SDS attribute files; Drongo keeps attributes in .xns-attributes, hidden as clutter) |
| attribute_here | yes | yes | **open** |
| AttributeFileDate | yes | yes | **open** |
| AttrInAccelFile | yes | yes | **open** |
| AttrToAccessList | yes | yes | **open** |
| AttrToAccessList4 | yes | yes | **open** |
| AttrToAccessList5 | yes | yes | **open** |
| AttrToBoolean | yes | yes | **open** |
| AttrToCardinal | yes | yes | **open** |
| AttrToCHNameString | yes | yes | **open** |
| AttrToFileID | yes | yes | **open** |
| AttrToLongCardinal | yes | yes | **open** |
| AttrToOrdering | yes | yes | **open** |
| AttrToPosition | yes | yes | **open** |
| AttrToString | yes | yes | **open** |
| AttrToUser | yes | yes | **open** |
| AttrTypeInSequence | yes | yes | **open** |
| Auth_CredCheck | yes |  | **open** |
| Authentication2_ChangeSimpleKey | yes | yes | **open** |
| Authentication2_ChangeStrongKey | yes | yes | **open** |
| Authentication2_CheckSimpleCredentials | yes | yes | **open** |
| Authentication2_CreateSimpleKey | yes | yes | **open** |
| Authentication2_CreateStrongKey | yes | yes | **open** |
| Authentication2_DeleteSimpleKey | yes | yes | **open** |
| Authentication2_DeleteStrongKey | yes | yes | **open** |
| Authentication2_GetStrongCredentials | yes | yes | **open** |
| BackoutChanges | yes | yes | **open** |
| bd_check | yes | yes | **open** |
| bdt_error | yes | yes | **open** |
| bdt_sink_chservers | yes |  | **open** |
| bdt_sink_servers | yes | yes | **open** |
| bdt_source_group_propid | yes | yes | **open** |
| bdt_termination_procedure | yes | yes | **open** |
| BooleanToAttr | yes | yes | **open** |
| BroadcastForServers | yes | yes | **open** |
| BuildAccelTable | yes | yes | **open** |
| BuildFilterTree | yes | yes | **open** |
| BuildSTTree | yes | yes | **open** |
| BusErrorSignalHandler | yes | yes | **open** |
| Bytes_Copy |  | yes | **open** |
| Cache_Get_Members | yes |  | **open** |
| Cache_Online_CHS_Addresses | yes | yes | **open** |
| Cache_Search_Member | yes |  | **open** |
| Cache_Sink_CHSMembers | yes |  | **open** |
| Cache_Sink_Doms | yes | yes | **open** |
| Cache_Sink_Members | yes | yes | **open** |
| Cache_Sink_Objects | yes | yes | **open** |
| Cache_Sink_Orgs | yes | yes | **open** |
| Cache_Sink_Servers | yes |  | **open** |
| Cache_Sink_Services | yes |  | **open** |
| Caching_CHSMembers | yes | yes | **open** |
| Caching_Domains | yes | yes | **open** |
| Caching_Members | yes | yes | **open** |
| Caching_Objects | yes | yes | **open** |
| Caching_Organizations | yes | yes | **open** |
| Caching_Servers | yes | yes | **open** |
| Caching_Services | yes | yes | **open** |
| cancel_continuance_timer | yes | yes | **open** |
| CardinalToAttr | yes | yes | **open** |
| cbcc_decrypt | yes |  | **open** |
| cbcc_encrypt | yes |  | **open** |
| CH_ExpandName | yes |  | **open** |
| ch_name_from_strings | yes | yes | **open** |
| CH_NameToString | yes | yes | **open** |
| CH_StringToName | yes | yes | **open** |
| ChangeAttribute | yes | yes | **open** |
| ChangeAttributesInAccelTable | yes | yes | **open** |
| ChangeAttrInSequence | yes | yes | **open** |
| ChangeEntry | yes | yes | **open** |
| ChangeExtAttribute | yes | yes | **open** |
| ChangeLock | yes | yes | **open** |
| ChangeMultiAttributes | yes | yes | **open** |
| ChangeMultiExtAttributes | yes | yes | **open** |
| ChangeOrderingFieldInAccelTable | yes | yes | **open** |
| ChangeValue | yes | yes | **open** |
| CHCS_AddSecondProperty |  | yes | **open** |
| check_against_null_handle | yes | yes | **open** |
| check_child_process_global_data | yes | yes | **open** |
| check_configuration_file | yes | yes | **open** |
| check_configuration_file_time | yes | yes | **open** |
| check_destination | yes | yes | **open** |
| check_destination_old | yes | yes | **open** |
| check_for_forbidden_attributes | yes | yes | checked (per-procedure tables (filing::forbidden)) |
| check_locks | yes | yes | **open** |
| check_not_failure | yes | yes | **open** |
| check_serialize_version | yes | yes | **open** |
| check_session | yes | yes | checked (token only, verifier not checked; 3000 s idle (set_continuance_timer)) |
| CheckAccelTableAttrs | yes | yes | **open** |
| CheckAccessControl | yes | yes | **open** |
| CheckAccessList | yes | yes | **open** |
| CheckAccessListAliases | yes | yes | **open** |
| CheckAccessListGroups | yes | yes | **open** |
| CheckAccessListNames | yes | yes | **open** |
| CheckAccessRights | yes | yes | checked (names then groups) |
| CheckAccessRightsToSubtree | yes | yes | checked (Copy, Serialize) |
| checkAllChildrenPids | yes | yes | **open** |
| CheckAttribute | yes | yes | checked (no value: AttributeValueError [disallowed, type]) |
| CheckChildrenPids | yes | yes | **open** |
| CheckEffectiveAccess | yes | yes | checked (file list, else parent default, domain administrator all) |
| CheckEntryPosition | yes | yes | **open** |
| CheckFIDtableEntry | yes | yes | **open** |
| CheckFileSizeConsistency | yes | yes | **open** |
| CheckFsSharedMemID | yes | yes | **open** |
| CheckGracePeriod | yes | yes | **open** |
| CheckLimit | yes | yes | checked (drawer subtreeSizeLimit) |
| CheckMainServersPids | yes | yes | **open** |
| CheckMembershipCache | yes | yes | **open** |
| CheckOrderingAttr | yes | yes | **open** |
| CheckOrderingAttrInSeq | yes | yes | **open** |
| CheckoutLicense | yes | yes | **open** |
| CheckPartition |  | yes | **open** |
| CheckPids | yes | yes | **open** |
| CheckPointAccelTable | yes | yes | **open** |
| CheckPositionsInDir | yes | yes | **open** |
| CheckSimpleCredsWithAuthServer | yes | yes | **open** |
| CheckUnixAccessRights | yes | yes | **open** |
| CheckUserNameAttr | yes | yes | **open** |
| CheckUserNameAttrInSeq | yes | yes | **open** |
| CheckXNSAccessRights | yes | yes | checked (defaulting up to the drawer) |
| ChekAccelFileAttrSeq | yes | yes | **open** |
| ChekKeyParityBits | yes | yes | **open** |
| childProcessTermination | yes | yes | **open** |
| CHServers_To_Address | yes | yes | **open** |
| CleanChildPid | yes | yes | **open** |
| CleanInternalHandles | yes | yes | **open** |
| CleanMainServerPid | yes | yes | **open** |
| CleanPid | yes | yes | **open** |
| Clear_Bytes |  | yes | **open** |
| ClearAccelTable | yes | yes | **open** |
| ClearDirTable | yes | yes | **open** |
| ClearFilterNode | yes | yes | **open** |
| Clearinghouse3_AddGroupProperty | yes | yes | **open** |
| Clearinghouse3_AddItemProperty | yes | yes | **open** |
| Clearinghouse3_AddMember | yes | yes | **open** |
| Clearinghouse3_AddSelf | yes | yes | **open** |
| Clearinghouse3_ChangeItem | yes | yes | **open** |
| Clearinghouse3_CreateAlias | yes | yes | **open** |
| Clearinghouse3_CreateObject | yes | yes | **open** |
| Clearinghouse3_DeleteAlias | yes | yes | **open** |
| Clearinghouse3_DeleteMember | yes | yes | **open** |
| Clearinghouse3_DeleteObject | yes | yes | **open** |
| Clearinghouse3_DeleteProperty | yes | yes | **open** |
| Clearinghouse3_DeleteSelf | yes | yes | **open** |
| Clearinghouse3_IsMember | yes | yes | **open** |
| Clearinghouse3_ListAliases | yes | yes | **open** |
| Clearinghouse3_ListAliasesOf | yes | yes | **open** |
| Clearinghouse3_ListDomain | yes |  | **open** |
| Clearinghouse3_ListDomains |  | yes | **open** |
| Clearinghouse3_ListDomainServed | yes |  | **open** |
| Clearinghouse3_ListDomainsServed |  | yes | **open** |
| Clearinghouse3_ListObjects | yes | yes | **open** |
| Clearinghouse3_ListOrganizations | yes | yes | **open** |
| Clearinghouse3_ListProperties | yes | yes | **open** |
| Clearinghouse3_LookupObject | yes | yes | **open** |
| Clearinghouse3_RetrieveAddresses | yes | yes | **open** |
| Clearinghouse3_RetrieveItem | yes | yes | **open** |
| Clearinghouse3_RetrieveMembers | yes | yes | **open** |
| ClearinghouseNameDefault | yes | yes | **open** |
| CloseAccelTable | yes | yes | **open** |
| CloseFIDtable | yes | yes | **open** |
| cmpFID | yes | yes | **open** |
| CmpnUnspecified | yes | yes | **open** |
| Compare_Lower_String | yes | yes | **open** |
| Compare_NSAddresses | yes | yes | **open** |
| Compare_Server_With_Service | yes | yes | **open** |
| Compare_Upper_String | yes | yes | **open** |
| CompareMemberShip | yes | yes | **open** |
| ComparePosition | yes | yes | **open** |
| ComparePositionAttributes | yes | yes | **open** |
| comparfn | yes | yes | **open** |
| complete_handle_from_pathname | yes | yes | **open** |
| CompleteAccelTable | yes | yes | **open** |
| CompNameInAttrSequences | yes | yes | **open** |
| CompStringAttributesCaseI | yes | yes | **open** |
| compute_checksum | yes | yes | **open** |
| ComputePosition | yes | yes | **open** |
| ConnectToNextCHS | yes | yes | **open** |
| ConnectToNextCHServers | yes | yes | **open** |
| console_message | yes | yes | **open** |
| continuance_expiration | yes | yes | **open** |
| convert_access_entry_4to5 | yes | yes | checked (Filing 4 access set word) |
| convert_access_entry_5to4 | yes | yes | checked (Filing 4 access set word) |
| Convert_ASCII_TO_XCC |  | yes | **open** |
| convert_attribute_access_4to5 | yes | yes | **open** |
| convert_attribute_access_5to4 | yes | yes | **open** |
| convert_attribute_size_4to5 | yes | yes | checked (pages) |
| convert_attribute_size_5to4 | yes | yes | checked (pages, rounded up) |
| convert_attributes_4to5 | yes | yes | **open** |
| convert_attributes_5to4 | yes | yes | **open** |
| convert_buffer_to_cr | yes | yes | **open** |
| convert_buffer_to_lf | yes | yes | **open** |
| Convert_String_Pas_To_Blocks |  | yes | **open** |
| copy_block | yes |  | **open** |
| copy_data_file | yes | yes | **open** |
| copy_directory | yes | yes | **open** |
| copy_file | yes | yes | **open** |
| copy_string | yes | yes | **open** |
| CopyAttribute | yes | yes | **open** |
| CopyKnownAccessTypes | yes | yes | **open** |
| correct_key_parity | yes |  | **open** |
| cour_addr_req | yes | yes | **open** |
| cour_bdt_finish | yes | yes | **open** |
| cour_bdt_fork | yes | yes | **open** |
| cour_begin_passthru | yes | yes | **open** |
| cour_begin_passthru_when_idle | yes | yes | **open** |
| cour_client_request | yes | yes | **open** |
| cour_close_conn | yes | yes | **open** |
| cour_close_other_conns |  | yes | **open** |
| cour_del_value | yes | yes | **open** |
| cour_end_passthru | yes | yes | **open** |
| cour_enter_service | yes | yes | **open** |
| cour_establish_conn | yes | yes | **open** |
| cour_establish_service | yes | yes | **open** |
| cour_get_ret | yes | yes | **open** |
| cour_get_value | yes | yes | **open** |
| cour_handoff_fork | yes | yes | **open** |
| cour_open_fd | yes | yes | **open** |
| cour_poll_service | yes | yes | **open** |
| cour_quit_service | yes | yes | **open** |
| cour_raise | yes | yes | **open** |
| cour_raise_system_error |  | yes | **open** |
| cour_register_helper | yes | yes | **open** |
| cour_rem_addr_req |  | yes | **open** |
| cour_reset_uid | yes | yes | **open** |
| cour_retrieve_item | yes | yes | **open** |
| Cour_Retrieve_Item | yes | yes | **open** |
| cour_send_call | yes | yes | **open** |
| cour_send_call_get_ret | yes | yes | **open** |
| cour_send_noproc_return | yes | yes | **open** |
| cour_send_return | yes | yes | **open** |
| cour_server_countdown | yes | yes | **open** |
| cour_set_value | yes | yes | **open** |
| cour_special_handoff_fork |  | yes | **open** |
| cour_timer | yes | yes | **open** |
| CpynUnspecified | yes | yes | **open** |
| CrashSignalHandler | yes | yes | **open** |
| Create_Strong_Key_From_Pas |  | yes | **open** |
| Create_Strong_Service_Pas |  | yes | **open** |
| CreateEmptyAttrFile | yes | yes | **open** |
| CreateUserGroup | yes | yes | **open** |
| Deallocate | yes | yes | **open** |
| DebugAttributeSequence | yes | yes | **open** |
| decrement_bdt_count | yes | yes | **open** |
| decrypt_block | yes |  | **open** |
| DegradeLock | yes | yes | **open** |
| del_hblklist | yes |  | **open** |
| delete_attribute_file | yes | yes | **open** |
| delete_data_file | yes | yes | **open** |
| delete_directory | yes | yes | **open** |
| delete_file | yes | yes | **open** |
| delete_file0 | yes | yes | **open** |
| delete_file1 | yes | yes | **open** |
| DeleteEntry | yes | yes | **open** |
| DeleteEntryInAccelTable | yes | yes | **open** |
| DeleteEntryInternal | yes | yes | **open** |
| DeleteFileID | yes | yes | **open** |
| DeleteFileIDFromPath | yes | yes | **open** |
| DeleteFileInAccFile | yes | yes | **open** |
| DeleteMember | yes | yes | **open** |
| DeletePartiallyCreatedFiles | yes | yes | **open** |
| DeleteSingleEntry | yes | yes | **open** |
| DeleteSubTree | yes | yes | **open** |
| DeleteTree | yes | yes | **open** |
| deserialize_contents | yes | yes | **open** |
| deserialize_data_file | yes | yes | **open** |
| deserialize_directory | yes | yes | checked (directory content kept, children made) |
| deserialize_file | yes | yes | **open** |
| deserialize_main_file | yes | yes | **open** |
| DetachChildServer | yes | yes | **open** |
| DisplayAccessEntry | yes | yes | **open** |
| DisplayAccessList | yes | yes | **open** |
| DisplayAccessType | yes | yes | **open** |
| DisplayAttribute | yes | yes | **open** |
| DisplayAttributeFile | yes | yes | **open** |
| DisplayAttributeInFile | yes | yes | **open** |
| DisplayAttributeSequence | yes | yes | **open** |
| DomainNameFromString | yes | yes | **open** |
| DummyLinkerFooler | yes | yes | **open** |
| DuplicateAttribute | yes | yes | **open** |
| DuplicateAttrSequence | yes | yes | **open** |
| DuplicatePosition | yes | yes | **open** |
| ecb_decrypt | yes |  | **open** |
| ecb_decrypt_sequence | yes |  | **open** |
| ecb_encrypt | yes |  | **open** |
| ecb_encrypt_sequence | yes |  | **open** |
| encrypt_block | yes |  | **open** |
| EndRPCCheckPointAccelTable | yes | yes | **open** |
| endxnsuent | yes | yes | **open** |
| enumerate_directory | yes | yes | **open** |
| equal_fid | yes | yes | **open** |
| equal_inode | yes | yes | **open** |
| equal_verifier | yes | yes | **open** |
| etext | yes |  | **open** |
| EvalBoolAgainstBoolAttr | yes | yes | **open** |
| EvalBooleanOp | yes | yes | **open** |
| EvalCardAgainstCardAttr | yes | yes | **open** |
| EvalDateAgainstDateAttr | yes | yes | **open** |
| EvalLongCaAgainstLongCaAttr | yes | yes | **open** |
| EvalLongCardinalOp | yes | yes | **open** |
| EvalPosAgainstPosAttr | yes | yes | **open** |
| EvalStringAgainstCHNameAttr | yes | yes | **open** |
| EvalStringAgainstStringAttr | yes | yes | **open** |
| EvalStringOp | yes | yes | **open** |
| EvaluateFilter | yes | yes | **open** |
| EvaluateFilterLeafNode | yes | yes | **open** |
| evalue_date_filter | yes | yes | **open** |
| evalue_filter | yes | yes | **open** |
| evalue_name_filter | yes | yes | **open** |
| evalue_position_filter | yes | yes | **open** |
| evalue_type_filter | yes | yes | **open** |
| evalue_version_filter | yes | yes | **open** |
| EvalVersionAgainstVersionAttr | yes | yes | **open** |
| ExistInAccelTable | yes | yes | **open** |
| Expand_DomainName | yes | yes | **open** |
| expand_hp | yes |  | **open** |
| Expand_Name | yes | yes | **open** |
| ExpandDefaultedAccessListAttr | yes | yes | checked (defaulted lists shown expanded) |
| ExpandUnixPath | yes | yes | **open** |
| ExtractAttributeFromSequence | yes | yes | **open** |
| FetchExtAttribute | yes | yes | **open** |
| FileDate | yes | yes | **open** |
| FileDirName | yes | yes | **open** |
| FileIDToAttr | yes | yes | **open** |
| FileNameFromPathname | yes | yes | **open** |
| FileUnique | yes | yes | **open** |
| FileUnique2 |  | yes | **open** |
| Filing5_ChangeAttributes | yes |  | **open** |
| Filing5_ChangeAttributes_Server |  | yes | **open** |
| Filing5_ChangeAttributes_Stub |  | yes | **open** |
| Filing5_ChangeControls | yes |  | **open** |
| Filing5_ChangeControls_Server |  | yes | **open** |
| Filing5_ChangeControls_Stub |  | yes | **open** |
| Filing5_Close | yes |  | **open** |
| Filing5_Close_Server |  | yes | **open** |
| Filing5_Close_Stub |  | yes | **open** |
| Filing5_Continue | yes |  | **open** |
| Filing5_Continue_Server |  | yes | **open** |
| Filing5_Continue_Stub |  | yes | **open** |
| Filing5_Copy | yes |  | **open** |
| Filing5_Copy_Server |  | yes | **open** |
| Filing5_Copy_Stub |  | yes | **open** |
| Filing5_Create | yes |  | **open** |
| Filing5_Create_Server |  | yes | **open** |
| Filing5_Create_Stub |  | yes | **open** |
| Filing5_Delete | yes |  | **open** |
| Filing5_Delete_Server |  | yes | **open** |
| Filing5_Delete_Stub |  | yes | **open** |
| Filing5_Deserialize | yes |  | **open** |
| Filing5_Deserialize_Server |  | yes | **open** |
| Filing5_Deserialize_Stub |  | yes | **open** |
| Filing5_Find | yes |  | **open** |
| Filing5_Find_Server |  | yes | **open** |
| Filing5_Find_Stub |  | yes | **open** |
| Filing5_GetAttributes | yes |  | **open** |
| Filing5_GetAttributes_Server |  | yes | **open** |
| Filing5_GetAttributes_Stub |  | yes | **open** |
| Filing5_GetControls | yes |  | **open** |
| Filing5_GetControls_Server |  | yes | **open** |
| Filing5_GetControls_Stub |  | yes | **open** |
| Filing5_List | yes |  | **open** |
| Filing5_List_Server |  | yes | **open** |
| Filing5_List_Stub |  | yes | **open** |
| Filing5_Logoff | yes |  | **open** |
| Filing5_Logoff_Server |  | yes | **open** |
| Filing5_Logoff_Stub |  | yes | **open** |
| Filing5_Logon | yes |  | **open** |
| Filing5_Logon_Server |  | yes | **open** |
| Filing5_Logon_Stub |  | yes | **open** |
| Filing5_Move | yes |  | **open** |
| Filing5_Move_Server |  | yes | **open** |
| Filing5_Move_Stub |  | yes | **open** |
| Filing5_Open | yes |  | **open** |
| Filing5_Open_Server |  | yes | **open** |
| Filing5_Open_Stub |  | yes | **open** |
| Filing5_Replace | yes |  | **open** |
| Filing5_Replace_Server |  | yes | **open** |
| Filing5_Replace_Stub |  | yes | **open** |
| Filing5_ReplaceBytes | yes |  | **open** |
| Filing5_ReplaceBytes_Server |  | yes | **open** |
| Filing5_ReplaceBytes_Stub |  | yes | **open** |
| Filing5_Retrieve | yes |  | **open** |
| Filing5_Retrieve_Server |  | yes | **open** |
| Filing5_Retrieve_Stub |  | yes | **open** |
| Filing5_RetrieveBytes | yes |  | **open** |
| Filing5_RetrieveBytes_Server |  | yes | **open** |
| Filing5_RetrieveBytes_Stub |  | yes | **open** |
| Filing5_Serialize | yes |  | **open** |
| Filing5_Serialize_Server |  | yes | **open** |
| Filing5_Serialize_Stub |  | yes | **open** |
| Filing5_Server |  | yes | **open** |
| Filing5_Store | yes |  | **open** |
| Filing5_Store_Server |  | yes | **open** |
| Filing5_Store_Stub |  | yes | **open** |
| Filing5_UnifyAccessLists | yes |  | **open** |
| Filing5_UnifyAccessLists_Server |  | yes | **open** |
| Filing5_UnifyAccessLists_Stub |  | yes | **open** |
| FillupStrWithChsName | yes | yes | **open** |
| FilterAttrSequence | yes | yes | **open** |
| FilterInAccelerator | yes | yes | **open** |
| FilterToFilterLeaveNode | yes | yes | **open** |
| find_address | yes | yes | **open** |
| Find_CHS_CB_From_NSAddress | yes | yes | **open** |
| Find_CHServer_CB_From_Name | yes | yes | **open** |
| Find_Domain_CB | yes | yes | **open** |
| find_if_is_directory | yes | yes | **open** |
| Find_Organization_CB | yes | yes | **open** |
| find_recursive_enumeration | yes | yes | **open** |
| Find_Server_CB_From_Name | yes | yes | **open** |
| Find_Server_CB_From_NSAddress | yes | yes | **open** |
| Find_Service_CB_From_Name | yes | yes | **open** |
| Find_Service_CB_From_NSAddress | yes | yes | **open** |
| FindAccelTable | yes | yes | **open** |
| FindEntryInAccelTable | yes | yes | **open** |
| FindVersionNumber |  | yes | **open** |
| FlushAndClose | yes | yes | **open** |
| found_file | yes | yes | **open** |
| Free_CHServer_CB | yes | yes | **open** |
| free_context | yes | yes | read (frees the context's file locks (free_file_locks)) |
| Free_Domain_CB | yes | yes | **open** |
| free_file_locks | yes | yes | **open** |
| Free_Organization_CB | yes | yes | **open** |
| Free_Server_CB | yes | yes | **open** |
| Free_Service_CB | yes | yes | **open** |
| FreeExtAttributes | yes | yes | **open** |
| FreeFilterNode | yes | yes | **open** |
| FreeFilterTree | yes | yes | **open** |
| freehblk | yes |  | **open** |
| from_external_handle | yes | yes | **open** |
| fs_alloc_stats | yes | yes | **open** |
| fs_bdt_read_end | yes |  | **open** |
| fs_bdt_read_fill_buffer | yes |  | **open** |
| fs_bdt_read_init | yes |  | **open** |
| fs_bdt_write_end | yes |  | **open** |
| fs_bdt_write_flush_buffer | yes |  | **open** |
| fs_bdt_write_init | yes |  | **open** |
| FS_ChangeAttributes | yes | yes | checked (unchanged name/version dropped, rights, fileInUse, childrenUniquelyNamed) |
| FS_ChangeControls | yes | yes | checked (only the named controls change; promote/degrade fileInUse; invalid lock and access rebuild not copied) |
| FS_Close | yes | yes | checked (temporary file deleted) |
| FS_Continue | yes | yes | checked (600 s) |
| FS_Copy | yes | yes | checked (read on subtree, add on destination, modified/read/temporary/version) |
| fs_cour_bdt_read | yes |  | **open** |
| fs_cour_bdt_write | yes |  | **open** |
| FS_Create | yes | yes | checked (forbidden, add on directory) |
| FS_Delete | yes | yes | checked (write on file, remove on parent, fileInUse) |
| FS_Deserialize | yes | yes | read (forbidden, add; serialized format not compared yet) |
| FS_Find | yes | yes | checked (read on directory) |
| FS_GetAttributes | yes | yes | checked (read on file or parent, defaulted lists expanded) |
| FS_GetControls | yes | yes | checked (access control = caller's rights) |
| FS_List | yes | yes | checked (read on directory, immediate only, unreadable subdirectories skipped) |
| FS_Logoff | yes | yes | checked (check_session, free_context (locks only); temporaries stay) |
| FS_Logon | yes | yes | checked (unknown volume serviceUnavailable; strong verifier 36000 s, ticks+1 returned (carry into time)) |
| FS_Move | yes | yes | checked (fileInUse, rights, loop) |
| FS_Open | yes | yes | checked (missing fileID, directoryRequired, fileID/name/pathname order, locks fileInUse) |
| FS_Replace | yes | yes | checked (forbidden, immediate only, write, created and modified renewed, dataSize and checksum taken and dropped) |
| FS_ReplaceBytes | yes | yes | checked (immediate only, write, created and modified renewed; Filing 4 too, end of file 0x1FFFFFFF) |
| FS_Retrieve | yes | yes | checked (immediate only, read, LF to CR for text) |
| FS_RetrieveBytes | yes | yes | checked (immediate only, read, range unreasonable, fileDamaged; Filing 4 too, end of file 0x1FFFFFFF) |
| FS_Serialize | yes | yes | checked (subtree read first, null sink returns, each file share-locked, read marked) |
| fs_stat | yes | yes | **open** |
| FS_Store | yes | yes | checked (forbidden, immediate only, add on directory) |
| fs_strtok | yes | yes | **open** |
| FS_UnifyAccessLists | yes | yes | checked (descendants defaulted) |
| garbage_collect_contexts | yes | yes | **open** |
| GarbageCollectEntry | yes | yes | **open** |
| gc_free | yes |  | **open** |
| gc_init | yes |  | **open** |
| gc_malloc | yes |  | **open** |
| gc_malloc_atomic | yes |  | **open** |
| gc_printf | yes |  | **open** |
| gc_realloc | yes |  | **open** |
| gcollect | yes |  | **open** |
| get_attribute_in_sequence_from_type | yes | yes | **open** |
| get_auth_err_msg | yes | yes | **open** |
| get_auth_pblm_msg | yes | yes | **open** |
| get_bdt_segment | yes | yes | **open** |
| get_children_uniquely_named_attributes | yes | yes | **open** |
| Get_CHS_Members | yes | yes | **open** |
| get_created_attributes | yes | yes | **open** |
| get_current_sp | yes |  | **open** |
| get_data_filename | yes | yes | checked (directory content in .XNSDirContent (Drongo .xns-content)) |
| get_default_access_list_attributes | yes | yes | **open** |
| get_default_checksum_attributes | yes | yes | **open** |
| get_default_is_temporaty_attributes | yes | yes | **open** |
| get_default_type_attributes | yes | yes | **open** |
| get_des_key_block | yes |  | **open** |
| get_directory_name | yes | yes | **open** |
| get_distinguished_name | yes | yes | **open** |
| get_file_handle | yes | yes | **open** |
| get_filed_attributes | yes | yes | **open** |
| get_handle_from_fid | yes | yes | **open** |
| get_is_directory | yes | yes | **open** |
| get_max_filename_length | yes | yes | **open** |
| get_modification_attributes | yes | yes | **open** |
| get_name | yes | yes | **open** |
| get_null_handle | yes | yes | **open** |
| get_null_read_attributes | yes | yes | **open** |
| get_null_subtreesizelimit_attributes | yes | yes | **open** |
| get_ordering_attributes | yes | yes | **open** |
| get_position_attributes | yes | yes | **open** |
| get_read_attributes | yes | yes | **open** |
| get_service_root | yes | yes | **open** |
| get_strong_verifier | yes |  | **open** |
| get_tty | yes | yes | **open** |
| get_unix_pathname | yes | yes | **open** |
| get_version | yes | yes | **open** |
| Get_XNS_User | yes | yes | **open** |
| GetAccelTable | yes | yes | **open** |
| GetAccessType | yes | yes | **open** |
| GetAllAttributes | yes | yes | **open** |
| GetAllExtAttributes | yes | yes | **open** |
| GetAllUnixFileAttributes | yes | yes | **open** |
| GetAttrFileSize | yes | yes | **open** |
| GetAttribute | yes | yes | **open** |
| GetAttributesInAccelTable | yes | yes | **open** |
| GetAttrInSequence | yes | yes | **open** |
| GetAttrInSequence0 | yes | yes | **open** |
| GetAttrInSequence1 | yes | yes | **open** |
| GetCalsType | yes | yes | **open** |
| GetChildrenCount | yes | yes | **open** |
| GetContextAccessRights | yes | yes | **open** |
| GetCurrentUser | yes | yes | **open** |
| GetDataFile | yes | yes | checked (directory content file) |
| GetDirectoryTable | yes | yes | **open** |
| GetEmptyAttributeSequence | yes | yes | **open** |
| GetEntryPosition | yes | yes | **open** |
| GetExplicitAccessList | yes | yes | **open** |
| GetExtAttribute | yes | yes | **open** |
| GetFIDkeyFromUnixPath | yes | yes | **open** |
| GetFileDrawer | yes | yes | **open** |
| GetFileIDFromUnixPath | yes | yes | **open** |
| GetFileIDFromUnixPathInternal | yes | yes | **open** |
| GetFileRandomDiscr | yes | yes | **open** |
| GetFilterAttributes | yes | yes | **open** |
| GetFilterAttributeTypes | yes | yes | **open** |
| GetFirstPosition | yes | yes | **open** |
| GetFsSharedMemID | yes | yes | **open** |
| GetGlobalChildrenCount | yes | yes | **open** |
| GetHashKey |  | yes | **open** |
| GetHighestVersion | yes | yes | **open** |
| GetHighestVersionFromPath | yes | yes | **open** |
| GetID | yes | yes | **open** |
| GetLastModifiedTime | yes | yes | **open** |
| GetLastPosition | yes | yes | **open** |
| GetLimitFromNode | yes | yes | **open** |
| GetLowestVersion | yes | yes | **open** |
| GetLowestVersionFromPath | yes | yes | **open** |
| GetMainServersCount | yes | yes | **open** |
| GetMidPosition | yes | yes | **open** |
| GetMultiAttributes | yes | yes | **open** |
| GetMultiExtAttributes | yes | yes | **open** |
| GetMultiUnixFileAttributes | yes | yes | **open** |
| GetNameVersion | yes | yes | **open** |
| GetNbOfSharedLocks | yes | yes | **open** |
| GetNbOfSubFilesUsed | yes | yes | **open** |
| GetNbOfUses | yes | yes | **open** |
| GetNetworkAddress | yes | yes | **open** |
| GetNumberOfChildren | yes | yes | **open** |
| GetOperationLogSize | yes | yes | **open** |
| GetOrderingAttr | yes | yes | **open** |
| GetOrderingType | yes | yes | **open** |
| GetParent | yes | yes | **open** |
| GetParentName | yes | yes | **open** |
| GetPathFromNode | yes | yes | **open** |
| GetPidsCount | yes | yes | **open** |
| GetPositionInAccelTable | yes | yes | **open** |
| GetSerAttributes | yes | yes | checked (kept/dropped attributes (serial::KEPT, DROPPED)) |
| GetSerInterpretedAttributes | yes | yes | **open** |
| GetSizeFromNode | yes | yes | **open** |
| GetSizeLimit | yes | yes | **open** |
| GetStoredSize | yes | yes | **open** |
| GetSubtreeSizeFromAttr | yes | yes | **open** |
| GetSubtreeSizeFromFile | yes | yes | **open** |
| getunix_name | yes | yes | **open** |
| getunix_name_NoClose | yes | yes | **open** |
| getunix_name_real | yes | yes | **open** |
| GetUnixEquivalentUser | yes | yes | **open** |
| GetUnixErrMsg | yes | yes | **open** |
| GetUnixFile_type | yes | yes | **open** |
| GetUnixFileAttribute | yes | yes | **open** |
| GetUnixFileFromXnsName | yes | yes | **open** |
| GetUnixPathFromFileID | yes | yes | **open** |
| GetVersion | yes | yes | **open** |
| getXNSuser | yes | yes | **open** |
| getxnsuser_ent | yes | yes | **open** |
| grab_context | yes | yes | **open** |
| Hash_Pas |  | yes | **open** |
| hashpass | yes | yes | **open** |
| hex_val | yes | yes | **open** |
| HighestVersion | yes | yes | **open** |
| holdsigs | yes |  | **open** |
| iGetNbOfSharedLocks | yes | yes | **open** |
| iGetNbOfSubFilesUsed | yes | yes | **open** |
| iGetNbOfUses | yes | yes | **open** |
| iIsExclusivelyLocked | yes | yes | **open** |
| increment_bdt_count_and_fork | yes | yes | **open** |
| Init_CHServers | yes | yes | **open** |
| init_context | yes | yes | **open** |
| init_context_area | yes | yes | **open** |
| Init_Domains | yes | yes | **open** |
| init_file_handle | yes | yes | **open** |
| init_hblklist | yes |  | **open** |
| init_multi_calls | yes | yes | **open** |
| Init_Organizations | yes | yes | **open** |
| Init_Servers | yes | yes | **open** |
| Init_Services | yes | yes | **open** |
| init_size_map | yes |  | **open** |
| InitAccelTable | yes | yes | **open** |
| InitAccess | yes | yes | **open** |
| InitContextLockFlags | yes | yes | **open** |
| InitializeScavLog | yes | yes | **open** |
| InitilizeOpLog | yes | yes | **open** |
| InitPidsArray | yes | yes | **open** |
| InsertEntryAfter | yes | yes | **open** |
| InsertEntryBefore | yes | yes | **open** |
| InsertEntryByDate | yes | yes | **open** |
| InsertEntryByName | yes | yes | **open** |
| InsertEntryByPosition | yes | yes | **open** |
| InsertEntryInTable | yes | yes | **open** |
| interprete_authentication_error | yes | yes | **open** |
| interprete_authentication_problem | yes | yes | **open** |
| interprete_controls | yes | yes | checked (defaults lock none, timeout 20, all access; invalid lock or access type ControlValueError [illegal, type]) |
| interprete_file_attributes_for_store | yes | yes | checked (unique names, missing name, limit) |
| interprete_scope | yes | yes | **open** |
| invisible_file_p | yes | yes | checked (.XNSDirContent and attribute files are no children (tree::is_clutter)) |
| iRenameHandles | yes | yes | **open** |
| is_correct_login | yes |  | **open** |
| is_current_context_locked | yes | yes | **open** |
| is_failure | yes | yes | **open** |
| Is_Member | yes | yes | **open** |
| is_not_failure | yes | yes | **open** |
| is_not_success | yes | yes | **open** |
| is_service_root | yes | yes | **open** |
| is_success | yes | yes | **open** |
| is_symbolic_link | yes | yes | **open** |
| is_type | yes | yes | **open** |
| is_unix_directory | yes | yes | **open** |
| IsAccessTypeKnown | yes | yes | **open** |
| isalnum | yes |  | **open** |
| isalpha | yes |  | **open** |
| isascii | yes |  | **open** |
| iscntrl | yes |  | **open** |
| isdigit | yes |  | **open** |
| IsExclusivelyLocked | yes | yes | **open** |
| IsExplicitName | yes | yes | **open** |
| isExtAttr | yes | yes | **open** |
| IsFsSharedMemIDValid | yes | yes | **open** |
| isgraph | yes |  | **open** |
| islower | yes |  | **open** |
| IsMasterKey | yes | yes | **open** |
| IsMediumFull | yes | yes | **open** |
| IsMember | yes | yes | **open** |
| IsMember_NoAlias | yes | yes | **open** |
| IsMemberOfGroup | yes | yes | **open** |
| IsMembershipCacheEntry | yes | yes | **open** |
| IsNullCompInChName | yes | yes | **open** |
| IsNullCompInChNameStr | yes | yes | **open** |
| isprint | yes |  | **open** |
| ispunct | yes |  | **open** |
| isspace | yes |  | **open** |
| isupper | yes |  | **open** |
| IsUserAttrType | yes | yes | **open** |
| IsVolumeOnline | yes | yes | **open** |
| isxdigit | yes |  | **open** |
| IsXnsAsciiFile | yes | yes | checked (type text: LF to CR on the way out) |
| ItemToString | yes | yes | **open** |
| l_allfeat | yes | yes | **open** |
| l_any_set | yes | yes | **open** |
| l_asc_date | yes | yes | **open** |
| l_basic_conn | yes | yes | **open** |
| l_bin_date | yes | yes | **open** |
| l_br | yes | yes | **open** |
| l_check | yes | yes | **open** |
| l_checkoff | yes | yes | **open** |
| l_cksum_ok | yes | yes | **open** |
| l_clr_rcv_queue |  | yes | **open** |
| l_conn_msg | yes | yes | **open** |
| l_connect | yes | yes | **open** |
| l_connect_port |  | yes | **open** |
| l_crypt | yes | yes | **open** |
| l_date | yes | yes | **open** |
| l_extract_date | yes | yes | **open** |
| l_featon | yes | yes | **open** |
| l_get_cksum | yes | yes | **open** |
| l_get_date | yes | yes | **open** |
| l_get_id | yes | yes | **open** |
| l_get_k_ver | yes |  | **open** |
| l_get_lfile |  | yes | **open** |
| l_get_port |  | yes | **open** |
| l_getattr | yes | yes | **open** |
| l_getattr_init | yes | yes | **open** |
| l_getexp | yes | yes | **open** |
| l_getid_type | yes |  | **open** |
| l_handshake | yes | yes | **open** |
| l_hbs | yes | yes | **open** |
| l_host | yes | yes | **open** |
| l_init_file | yes | yes | **open** |
| l_int_month | yes | yes | **open** |
| l_k_check | yes |  | **open** |
| l_kern_peek | yes |  | **open** |
| l_key | yes | yes | **open** |
| l_lfclose |  | yes | **open** |
| l_lfgets |  | yes | **open** |
| l_lfseek |  | yes | **open** |
| l_master_list | yes |  | **open** |
| l_master_list_lfp |  | yes | **open** |
| l_modify | yes | yes | **open** |
| l_movelong | yes | yes | **open** |
| l_msg_cksum | yes | yes | **open** |
| l_msgrdy | yes | yes | **open** |
| l_open_file | yes | yes | **open** |
| l_parse_feature_line | yes | yes | **open** |
| l_parse_server_line | yes | yes | **open** |
| l_rcvheart | yes | yes | **open** |
| l_rcvmsg | yes | yes | **open** |
| l_rcvmsg_type |  | yes | **open** |
| l_read_lfile |  | yes | **open** |
| l_select_one | yes | yes | **open** |
| l_sndmsg | yes | yes | **open** |
| l_start_ok | yes | yes | **open** |
| l_str_crypt | yes | yes | **open** |
| l_str_dcrypt | yes | yes | **open** |
| l_string_key | yes | yes | **open** |
| l_upgrade_feat | yes | yes | **open** |
| l_zinit | yes | yes | **open** |
| lis_getunitid |  | yes | **open** |
| lm_auth_data | yes | yes | **open** |
| lm_check | yes | yes | **open** |
| lm_checkout | yes | yes | **open** |
| lm_disconn | yes | yes | **open** |
| lm_display | yes | yes | **open** |
| lm_errstring | yes | yes | **open** |
| lm_flush_config | yes | yes | **open** |
| lm_get_config | yes | yes | **open** |
| lm_gethostid | yes |  | **open** |
| lm_getid_type |  | yes | **open** |
| lm_hostname | yes | yes | **open** |
| lm_idle | yes | yes | **open** |
| lm_init | yes | yes | **open** |
| lm_lic_where | yes | yes | **open** |
| lm_master_list |  | yes | **open** |
| lm_next_conf | yes | yes | **open** |
| lm_perror | yes | yes | **open** |
| lm_set_attr | yes | yes | **open** |
| lm_setup | yes | yes | **open** |
| lm_status | yes | yes | **open** |
| lm_test_conf | yes | yes | **open** |
| lm_timer | yes | yes | **open** |
| lm_username | yes | yes | **open** |
| load_configuration_file | yes | yes | **open** |
| local_address | yes | yes | **open** |
| local_address_with_net | yes | yes | **open** |
| lock_allocation_table | yes | yes | **open** |
| lock_context | yes | yes | **open** |
| lock_context_and_allocation | yes | yes | **open** |
| lock_father | yes | yes | **open** |
| lock_file_locks | yes | yes | **open** |
| LockFile | yes | yes | **open** |
| LongCardinalToAttr | yes | yes | **open** |
| Lookup_CHServers_Address | yes | yes | **open** |
| Lookup_WellKnown_CHServers | yes | yes | **open** |
| LookupDistinguishedName | yes | yes | **open** |
| LookupServiceRoot | yes | yes | **open** |
| lowercase | yes | yes | **open** |
| lowercasen | yes | yes | **open** |
| LowestVersion | yes | yes | **open** |
| lu_getdtablesize |  | yes | **open** |
| lu_gethostid |  | yes | **open** |
| main | yes | yes | **open** |
| make_control_sequence | yes | yes | **open** |
| MakeAttributesWithTypes | yes | yes | **open** |
| MakeAuth1SimCredsVer | yes | yes | **open** |
| MakeDataFileName | yes | yes | **open** |
| MakeDirectoryName | yes | yes | **open** |
| MakeEntryFromAttributes | yes | yes | **open** |
| MakeEntryFromFile | yes | yes | **open** |
| MakeFileName | yes | yes | **open** |
| MakeLocalAddressString | yes | yes | **open** |
| MakeOplogPath | yes | yes | **open** |
| MakeScavLogPath | yes | yes | **open** |
| MakeSimCredsAndVer | yes | yes | **open** |
| MakeSimCredsVer | yes | yes | **open** |
| MakeSimpleCredsAndVerifier | yes | yes | **open** |
| MakeStrongCredsAndVerifier | yes |  | **open** |
| MakeUnixName | yes | yes | **open** |
| MakeVersion | yes | yes | **open** |
| mark | yes |  | **open** |
| mark_all | yes |  | **open** |
| mark_regs | yes |  | **open** |
| mark_roots | yes |  | **open** |
| MaskPosition | yes | yes | **open** |
| match | yes | yes | **open** |
| MemberFromString | yes | yes | **open** |
| MembershipCacheMaint | yes | yes | **open** |
| MergeAttributeSequences | yes | yes | **open** |
| MergeAttrSeqsAndClear | yes | yes | **open** |
| MidPosWithEnd | yes | yes | **open** |
| MidPosWithStart | yes | yes | **open** |
| NameFromString | yes | yes | **open** |
| new_hblk | yes |  | **open** |
| new_local_address | yes | yes | **open** |
| NewPositionForEntry | yes | yes | **open** |
| NullAttribute | yes | yes | **open** |
| OpenFIDtable | yes | yes | **open** |
| OrderingToAttr | yes | yes | **open** |
| our_bdt_read_abort |  | yes | **open** |
| our_bdt_read_end |  | yes | **open** |
| our_bdt_read_fill_buffer |  | yes | **open** |
| our_bdt_read_init |  | yes | **open** |
| our_bdt_write_abort |  | yes | **open** |
| our_bdt_write_end |  | yes | **open** |
| our_bdt_write_flush_buffer |  | yes | **open** |
| our_bdt_write_init |  | yes | **open** |
| our_cour_bdt_read |  | yes | **open** |
| our_cour_bdt_write |  | yes | **open** |
| pass_filter | yes | yes | **open** |
| PassFilter | yes | yes | **open** |
| password_prompt | yes | yes | **open** |
| PositionToAttr | yes | yes | **open** |
| PositionUnavailableError | yes | yes | **open** |
| PreAllocateAccelFileSeq | yes | yes | **open** |
| PrefixSpecialChars |  | yes | **open** |
| PreForkCheckPointAccelTable | yes | yes | **open** |
| Print_Bytes |  | yes | **open** |
| Print_Bytes_Bit |  | yes | **open** |
| Print_Bytes_Decimal |  | yes | **open** |
| Print_Bytes_Octal |  | yes | **open** |
| PrintAccelTable | yes | yes | **open** |
| printbytes | yes | yes | **open** |
| PrintDirTable | yes | yes | **open** |
| PrintEntry | yes | yes | **open** |
| PrintProperties | yes | yes | **open** |
| PrintStringName | yes | yes | **open** |
| Process_Clr3_ErrorCodes | yes | yes | **open** |
| ProcessDirChildren | yes | yes | **open** |
| ProcessSimpleAuth | yes | yes | read (Auth service check, distinguished name) |
| ProcessStrongAuth | yes | yes | checked (credentialsExpired, verifierExpired past-only, reply verifier) |
| PromoteLock | yes | yes | **open** |
| PropagateSubtreeChanges | yes | yes | **open** |
| PurgeAccelTable | yes | yes | **open** |
| put_attributes | yes | yes | checked (the attribute sequence) |
| put_contents | yes | yes | checked (content in segments, text LF to CR, last byte flag; symbolic link null (not copied)) |
| put_last_attribute_sequence | yes | yes | **open** |
| put_last_segment | yes | yes | **open** |
| put_mark_stack_bottom | yes |  | **open** |
| put_null_contents | yes | yes | checked (empty last segment, TRUE) |
| put_number_of_children | yes | yes | checked (CARDINAL after the content) |
| put_segment | yes | yes | **open** |
| put_version_in_handle | yes | yes | **open** |
| raise | yes |  | **open** |
| read_filter | yes | yes | **open** |
| ReadAccelFile | yes | yes | **open** |
| ReadAttributeFile | yes | yes | **open** |
| ReadAttributeFilei | yes | yes | **open** |
| ReadAttrPrtDebugInfo | yes | yes | **open** |
| ReadEntry | yes | yes | **open** |
| real_text_file_p | yes | yes | **open** |
| reclaim | yes |  | **open** |
| RecordChildPid | yes | yes | **open** |
| RecordMainServerPid | yes | yes | **open** |
| RecordPid | yes | yes | **open** |
| recursive_enumeration | yes | yes | **open** |
| register_file | yes | yes | **open** |
| RejectErrorToString |  | yes | **open** |
| release | yes | yes | **open** |
| release_context_locks | yes | yes | **open** |
| ReleaseAllContextsLocks | yes | yes | **open** |
| ReleaseExclusiveImplicitLock | yes | yes | **open** |
| ReleaseExclusiveLock | yes | yes | **open** |
| ReleaseSharedImplicitLock | yes | yes | **open** |
| ReleaseSharedLock | yes | yes | **open** |
| remote_address | yes | yes | **open** |
| RemoveAttributeFromSequence | yes | yes | **open** |
| RemoveEntry | yes | yes | **open** |
| RemoveNullAttributesFromSequence | yes | yes | **open** |
| RenameHandles | yes | yes | **open** |
| reset_continuance_timer | yes | yes | **open** |
| ResetFIDInconsistent | yes | yes | **open** |
| ResetLogAndFree | yes | yes | **open** |
| restore_context | yes | yes | **open** |
| restore_current_context | yes | yes | **open** |
| ReturnAccessError | yes | yes | **open** |
| ReturnArgumentError | yes | yes | **open** |
| ReturnAttributeTypeError | yes | yes | **open** |
| ReturnAttributeValueError | yes | yes | **open** |
| ReturnAuthenticationError | yes | yes | **open** |
| ReturnConnectionError | yes | yes | **open** |
| ReturnControlTypeError | yes | yes | **open** |
| ReturnControlValueError | yes | yes | **open** |
| ReturnHandleError | yes | yes | **open** |
| ReturnInsertionError | yes | yes | **open** |
| ReturnNoSuchProcedureValueError | yes | yes | **open** |
| ReturnRangeError | yes | yes | **open** |
| ReturnScopeTypeError | yes | yes | **open** |
| ReturnScopeValueError | yes | yes | **open** |
| ReturnServiceError | yes | yes | **open** |
| ReturnSessionError | yes | yes | **open** |
| ReturnSpaceError | yes | yes | **open** |
| ReturnTransferError | yes | yes | **open** |
| ReturnUndefinedError | yes | yes | **open** |
| RPC_End_CleanUp | yes | yes | **open** |
| RPC_Start | yes | yes | **open** |
| rpc_Timeout | yes | yes | **open** |
| save_regs_in_stack | yes |  | **open** |
| SaveAccelTable | yes | yes | **open** |
| SaveExtAttributes | yes | yes | **open** |
| SaveFsSharedMemID | yes | yes | **open** |
| Search_For_Member |  | yes | **open** |
| SegViolationSignalHandler | yes | yes | **open** |
| send_attributes | yes | yes | **open** |
| serialize_file | yes | yes | checked (attributes, content (dir: .XNSDirContent or null), children count; read marked) |
| server_Filing5_ChangeAttributes | yes |  | **open** |
| server_Filing5_ChangeControls | yes |  | **open** |
| server_Filing5_Close | yes |  | **open** |
| server_Filing5_Continue | yes |  | **open** |
| server_Filing5_Copy | yes |  | **open** |
| server_Filing5_Create | yes |  | **open** |
| server_Filing5_Delete | yes |  | **open** |
| server_Filing5_Deserialize | yes |  | **open** |
| server_Filing5_establish_another | yes | yes | **open** |
| server_Filing5_Find | yes |  | **open** |
| server_Filing5_GetAttributes | yes |  | **open** |
| server_Filing5_GetControls | yes |  | **open** |
| server_Filing5_List | yes |  | **open** |
| server_Filing5_Logoff | yes |  | **open** |
| server_Filing5_Logon | yes |  | **open** |
| server_Filing5_Move | yes |  | **open** |
| server_Filing5_Open | yes |  | **open** |
| server_Filing5_Replace | yes |  | **open** |
| server_Filing5_ReplaceBytes | yes |  | **open** |
| server_Filing5_Retrieve | yes |  | **open** |
| server_Filing5_RetrieveBytes | yes |  | **open** |
| server_Filing5_Serialize | yes |  | **open** |
| server_Filing5_Store | yes |  | **open** |
| server_Filing5_UnifyAccessLists | yes |  | **open** |
| ServerExit | yes | yes | **open** |
| ServerStart | yes | yes | **open** |
| set_access_to_defaulted | yes | yes | checked (UnifyAccessLists) |
| Set_CHS_Address | yes | yes | **open** |
| set_continuance_timer | yes | yes | **open** |
| set_des_key_block | yes |  | **open** |
| set_des_password | yes |  | **open** |
| set_filedate_from_xns | yes | yes | **open** |
| set_key | yes |  | **open** |
| Set_String_To_Lowercase | yes | yes | **open** |
| SetAccessType | yes | yes | **open** |
| SetExclusiveImplicitLock | yes | yes | **open** |
| SetExclusiveLock | yes | yes | **open** |
| SetFIDInconsistent | yes | yes | **open** |
| SetFileModeBit | yes | yes | **open** |
| SetGroupExecBit | yes | yes | **open** |
| SetNodeLimit | yes | yes | **open** |
| SetNodePath | yes | yes | **open** |
| SetNodeSize | yes | yes | **open** |
| SetSharedImplicitLock | yes | yes | **open** |
| SetSharedLock | yes | yes | **open** |
| SetSizeLimit | yes | yes | **open** |
| SetWorldExecBit | yes | yes | **open** |
| setxnsuent | yes | yes | **open** |
| ShiftAttrSeq | yes | yes | **open** |
| ShowHostAddress | yes | yes | **open** |
| ShowService | yes | yes | **open** |
| SigChildSignalHandler | yes | yes | **open** |
| simple_directory_recursion | yes | yes | **open** |
| SortAccelTable | yes | yes | **open** |
| start | yes |  | **open** |
| StopServiceSignalHandler_Child | yes | yes | **open** |
| StopServiceSignalHandler_MainServer | yes | yes | **open** |
| StoreAccelTable | yes | yes | **open** |
| str_to_bin | yes | yes | **open** |
| strcmpci | yes | yes | **open** |
| string_to_property | yes | yes | **open** |
| StringFromName | yes | yes | **open** |
| StringToAttr | yes | yes | **open** |
| StringToItem | yes | yes | **open** |
| stringtotype | yes | yes | **open** |
| strinsert | yes | yes | **open** |
| StripUnixPath | yes | yes | **open** |
| strong_key_does_not_exists | yes | yes | **open** |
| strtolower | yes | yes | **open** |
| strtoupper | yes | yes | **open** |
| SubtractRootSizes | yes | yes | **open** |
| SubtreeSizeUtility | yes | yes | **open** |
| sufficient_hb | yes |  | **open** |
| SuspiciousXnsNameInEntry | yes | yes | **open** |
| TableEntryFilename | yes | yes | **open** |
| TempAttrToOrdering | yes | yes | **open** |
| termset | yes | yes | **open** |
| TheOnlyPid | yes | yes | **open** |
| TimeStampCurrentContext | yes | yes | **open** |
| tl_mark | yes |  | **open** |
| tl_mark_all | yes |  | **open** |
| to_external_handle | yes | yes | **open** |
| toascii | yes |  | **open** |
| ToLower |  | yes | **open** |
| TPN_equal |  | yes | **open** |
| TraverseSTTree | yes | yes | **open** |
| typetostring | yes | yes | **open** |
| unix_raise | yes | yes | **open** |
| unix_to_xnstime | yes | yes | **open** |
| UnixToXnsName | yes | yes | **open** |
| UnixToXnsPathname | yes | yes | **open** |
| unlock_allocation_table | yes | yes | **open** |
| unlock_context | yes | yes | **open** |
| unlock_context_and_allocation | yes | yes | **open** |
| unlock_current_context | yes | yes | **open** |
| unlock_father | yes | yes | **open** |
| unlock_file_locks | yes | yes | **open** |
| UnMaskPosition | yes | yes | **open** |
| UnprefixSpecialChars |  | yes | **open** |
| UnsetFileModeBit | yes | yes | **open** |
| UnsetGroupExecBit | yes | yes | **open** |
| UnsetWorldExecBit | yes | yes | **open** |
| UpdateAccessFromEntry | yes | yes | **open** |
| UpdateAttributeFile | yes | yes | **open** |
| UpdateContextAccessRights | yes | yes | **open** |
| UpdateEntryInAccelTable | yes | yes | **open** |
| UpdateEntryPosition | yes | yes | **open** |
| UpdateMembershipCache | yes | yes | **open** |
| UpdateUnixPathForFileID | yes | yes | **open** |
| uppercase | yes | yes | **open** |
| uppercasen | yes | yes | **open** |
| user_prompt | yes | yes | **open** |
| UserMatches | yes | yes | **open** |
| UserToAttr | yes | yes | **open** |
| verifier_from_context | yes | yes | **open** |
| verifier_to_context | yes | yes | **open** |
| VerifyLicence |  | yes | **open** |
| WeLockedContext | yes | yes | **open** |
| WriteAttribute | yes | yes | **open** |
| xns_ctime | yes | yes | **open** |
| xns_to_unixtime | yes | yes | **open** |
| XNSCatFF00 | yes | yes | **open** |
| XnsToUnixPathname | yes | yes | **open** |
| XOR_64_Bit |  | yes | **open** |
| xor_block | yes |  | **open** |

## fileservice-p10.v4: Filing 4 server (51/1091)

Drongo: src/xns/filing

| Function | SDS 12 | SDS 14 | Status |
|---|---|---|---|
| AccelFileName | yes | yes | **open** |
| AccessListToAttr | yes | yes | **open** |
| AccessListToAttr4 | yes | yes | **open** |
| AccessListToAttr5 | yes | yes | **open** |
| AcquireExclusiveImplicitLock | yes | yes | **open** |
| AcquireSharedImplicitLock | yes | yes | **open** |
| add_attr_seq_in_sequence | yes | yes | **open** |
| Add_DBS_SecondaryProperty | yes | yes | **open** |
| add_hblklist | yes |  | **open** |
| Add_SecondaryProperty |  | yes | **open** |
| AddAccelTable | yes | yes | **open** |
| AddAllExtAttributes | yes | yes | **open** |
| AddAttrInSequence | yes | yes | **open** |
| addAttrSeqInPreallocSequence | yes | yes | **open** |
| AddAttrToAttrRecord | yes | yes | **open** |
| AddEntryChangeAttr | yes | yes | **open** |
| AddEntryCopy | yes | yes | **open** |
| AddEntryCreate | yes | yes | **open** |
| AddEntryDelete | yes | yes | **open** |
| AddEntryDeserialize | yes | yes | **open** |
| AddEntryInAccelTable | yes | yes | **open** |
| AddEntryInTable | yes | yes | **open** |
| AddEntryInternal | yes | yes | **open** |
| AddEntryMove | yes | yes | **open** |
| AddEntryRename | yes | yes | **open** |
| AddEntryStore | yes | yes | **open** |
| AddFileInAccelTable | yes | yes | **open** |
| AddGroupPropertyID | yes | yes | **open** |
| AddMember | yes | yes | **open** |
| AddRandomDiscrAttribute | yes | yes | **open** |
| affiche | yes |  | **open** |
| AllFilesUnique | yes | yes | **open** |
| alloc_context | yes | yes | **open** |
| alloc_file_handle | yes | yes | **open** |
| alloc_file_handle0 | yes | yes | **open** |
| alloc_internal_file_handle | yes | yes | **open** |
| allocaobj | yes |  | **open** |
| Allocate | yes | yes | **open** |
| Allocate_Sequence_of_Unspecified | yes | yes | **open** |
| AllocateFilterNode | yes | yes | **open** |
| AllocateSTNode | yes | yes | **open** |
| allochblk | yes |  | **open** |
| allocobj | yes |  | **open** |
| AreSimpleCredentialsValid | yes | yes | **open** |
| ASCIItoInteger | yes | yes | **open** |
| AssignNewPositionsForDir | yes | yes | **open** |
| AssignNewPositionsForTable | yes | yes | **open** |
| ATH_BUILD_KEY |  | yes | **open** |
| ATH_DECRYPT_CBCC |  | yes | **open** |
| ATH_ENCRYPT_CBCC |  | yes | **open** |
| ATH_ENCRYPT_ECB |  | yes | **open** |
| ATH_SET_ODD_PARITY |  | yes | **open** |
| atoib |  | yes | **open** |
| AttrDirAccess | yes | yes | **open** |
| AttrDirName | yes | yes | **open** |
| AttrFileAccess | yes | yes | **open** |
| AttrFileName | yes | yes | **open** |
| attribute_file_p | yes | yes | n/a (SDS attribute files; Drongo keeps attributes in .xns-attributes, hidden as clutter) |
| attribute_here | yes | yes | **open** |
| AttributeFileDate | yes | yes | **open** |
| AttrInAccelFile | yes | yes | **open** |
| AttrToAccessList | yes | yes | **open** |
| AttrToAccessList4 | yes | yes | **open** |
| AttrToAccessList5 | yes | yes | **open** |
| AttrToBoolean | yes | yes | **open** |
| AttrToCardinal | yes | yes | **open** |
| AttrToCHNameString | yes | yes | **open** |
| AttrToFileID | yes | yes | **open** |
| AttrToLongCardinal | yes | yes | **open** |
| AttrToOrdering | yes | yes | **open** |
| AttrToPosition | yes | yes | **open** |
| AttrToString | yes | yes | **open** |
| AttrToUser | yes | yes | **open** |
| AttrTypeInSequence | yes | yes | **open** |
| Auth_CredCheck | yes |  | **open** |
| Authentication2_ChangeSimpleKey | yes | yes | **open** |
| Authentication2_ChangeStrongKey | yes | yes | **open** |
| Authentication2_CheckSimpleCredentials | yes | yes | **open** |
| Authentication2_CreateSimpleKey | yes | yes | **open** |
| Authentication2_CreateStrongKey | yes | yes | **open** |
| Authentication2_DeleteSimpleKey | yes | yes | **open** |
| Authentication2_DeleteStrongKey | yes | yes | **open** |
| Authentication2_GetStrongCredentials | yes | yes | **open** |
| BackoutChanges | yes | yes | **open** |
| bd_check | yes | yes | **open** |
| bdt_error | yes | yes | **open** |
| bdt_sink_chservers | yes |  | **open** |
| bdt_sink_servers | yes | yes | **open** |
| bdt_source_group_propid | yes | yes | **open** |
| bdt_termination_procedure | yes | yes | **open** |
| BooleanToAttr | yes | yes | **open** |
| BroadcastForServers | yes | yes | **open** |
| BuildAccelTable | yes | yes | **open** |
| BuildFilterTree | yes | yes | **open** |
| BuildSTTree | yes | yes | **open** |
| BusErrorSignalHandler | yes | yes | **open** |
| Bytes_Copy |  | yes | **open** |
| Cache_Get_Members | yes |  | **open** |
| Cache_Online_CHS_Addresses | yes | yes | **open** |
| Cache_Search_Member | yes |  | **open** |
| Cache_Sink_CHSMembers | yes |  | **open** |
| Cache_Sink_Doms | yes | yes | **open** |
| Cache_Sink_Members | yes | yes | **open** |
| Cache_Sink_Objects | yes | yes | **open** |
| Cache_Sink_Orgs | yes | yes | **open** |
| Cache_Sink_Servers | yes |  | **open** |
| Cache_Sink_Services | yes |  | **open** |
| Caching_CHSMembers | yes | yes | **open** |
| Caching_Domains | yes | yes | **open** |
| Caching_Members | yes | yes | **open** |
| Caching_Objects | yes | yes | **open** |
| Caching_Organizations | yes | yes | **open** |
| Caching_Servers | yes | yes | **open** |
| Caching_Services | yes | yes | **open** |
| cancel_continuance_timer | yes | yes | **open** |
| CardinalToAttr | yes | yes | **open** |
| cbcc_decrypt | yes |  | **open** |
| cbcc_encrypt | yes |  | **open** |
| CH_ExpandName | yes |  | **open** |
| ch_name_from_strings | yes | yes | **open** |
| CH_NameToString | yes | yes | **open** |
| CH_StringToName | yes | yes | **open** |
| ChangeAttribute | yes | yes | **open** |
| ChangeAttributesInAccelTable | yes | yes | **open** |
| ChangeAttrInSequence | yes | yes | **open** |
| ChangeEntry | yes | yes | **open** |
| ChangeExtAttribute | yes | yes | **open** |
| ChangeLock | yes | yes | **open** |
| ChangeMultiAttributes | yes | yes | **open** |
| ChangeMultiExtAttributes | yes | yes | **open** |
| ChangeOrderingFieldInAccelTable | yes | yes | **open** |
| ChangeValue | yes | yes | **open** |
| CHCS_AddSecondProperty |  | yes | **open** |
| check_against_null_handle | yes | yes | **open** |
| check_child_process_global_data | yes | yes | **open** |
| check_configuration_file | yes | yes | **open** |
| check_configuration_file_time | yes | yes | **open** |
| check_destination | yes | yes | **open** |
| check_destination_old | yes | yes | **open** |
| check_for_forbidden_attributes | yes | yes | checked (per-procedure tables (filing::forbidden)) |
| check_locks | yes | yes | **open** |
| check_not_failure | yes | yes | **open** |
| check_serialize_version | yes | yes | **open** |
| check_session | yes | yes | checked (token only, verifier not checked; 3000 s idle (set_continuance_timer)) |
| CheckAccelTableAttrs | yes | yes | **open** |
| CheckAccessControl | yes | yes | **open** |
| CheckAccessList | yes | yes | **open** |
| CheckAccessListAliases | yes | yes | **open** |
| CheckAccessListGroups | yes | yes | **open** |
| CheckAccessListNames | yes | yes | **open** |
| CheckAccessRights | yes | yes | checked (names then groups) |
| CheckAccessRightsToSubtree | yes | yes | checked (Copy, Serialize) |
| checkAllChildrenPids | yes | yes | **open** |
| CheckAttribute | yes | yes | checked (no value: AttributeValueError [disallowed, type]) |
| CheckChildrenPids | yes | yes | **open** |
| CheckEffectiveAccess | yes | yes | checked (file list, else parent default, domain administrator all) |
| CheckEntryPosition | yes | yes | **open** |
| CheckFIDtableEntry | yes | yes | **open** |
| CheckFileSizeConsistency | yes | yes | **open** |
| CheckFsSharedMemID | yes | yes | **open** |
| CheckGracePeriod | yes | yes | **open** |
| CheckLimit | yes | yes | checked (drawer subtreeSizeLimit) |
| CheckMainServersPids | yes | yes | **open** |
| CheckMembershipCache | yes | yes | **open** |
| CheckOrderingAttr | yes | yes | **open** |
| CheckOrderingAttrInSeq | yes | yes | **open** |
| CheckoutLicense | yes | yes | **open** |
| CheckPartition |  | yes | **open** |
| CheckPids | yes | yes | **open** |
| CheckPointAccelTable | yes | yes | **open** |
| CheckPositionsInDir | yes | yes | **open** |
| CheckSimpleCredsWithAuthServer | yes | yes | **open** |
| CheckUnixAccessRights | yes | yes | **open** |
| CheckUserNameAttr | yes | yes | **open** |
| CheckUserNameAttrInSeq | yes | yes | **open** |
| CheckXNSAccessRights | yes | yes | checked (defaulting up to the drawer) |
| ChekAccelFileAttrSeq | yes | yes | **open** |
| ChekKeyParityBits | yes | yes | **open** |
| childProcessTermination | yes | yes | **open** |
| CHServers_To_Address | yes | yes | **open** |
| CleanChildPid | yes | yes | **open** |
| CleanInternalHandles | yes | yes | **open** |
| CleanMainServerPid | yes | yes | **open** |
| CleanPid | yes | yes | **open** |
| Clear_Bytes |  | yes | **open** |
| ClearAccelTable | yes | yes | **open** |
| ClearDirTable | yes | yes | **open** |
| ClearFilterNode | yes | yes | **open** |
| Clearinghouse3_AddGroupProperty | yes | yes | **open** |
| Clearinghouse3_AddItemProperty | yes | yes | **open** |
| Clearinghouse3_AddMember | yes | yes | **open** |
| Clearinghouse3_AddSelf | yes | yes | **open** |
| Clearinghouse3_ChangeItem | yes | yes | **open** |
| Clearinghouse3_CreateAlias | yes | yes | **open** |
| Clearinghouse3_CreateObject | yes | yes | **open** |
| Clearinghouse3_DeleteAlias | yes | yes | **open** |
| Clearinghouse3_DeleteMember | yes | yes | **open** |
| Clearinghouse3_DeleteObject | yes | yes | **open** |
| Clearinghouse3_DeleteProperty | yes | yes | **open** |
| Clearinghouse3_DeleteSelf | yes | yes | **open** |
| Clearinghouse3_IsMember | yes | yes | **open** |
| Clearinghouse3_ListAliases | yes | yes | **open** |
| Clearinghouse3_ListAliasesOf | yes | yes | **open** |
| Clearinghouse3_ListDomain | yes |  | **open** |
| Clearinghouse3_ListDomains |  | yes | **open** |
| Clearinghouse3_ListDomainServed | yes |  | **open** |
| Clearinghouse3_ListDomainsServed |  | yes | **open** |
| Clearinghouse3_ListObjects | yes | yes | **open** |
| Clearinghouse3_ListOrganizations | yes | yes | **open** |
| Clearinghouse3_ListProperties | yes | yes | **open** |
| Clearinghouse3_LookupObject | yes | yes | **open** |
| Clearinghouse3_RetrieveAddresses | yes | yes | **open** |
| Clearinghouse3_RetrieveItem | yes | yes | **open** |
| Clearinghouse3_RetrieveMembers | yes | yes | **open** |
| ClearinghouseNameDefault | yes | yes | **open** |
| CloseAccelTable | yes | yes | **open** |
| CloseFIDtable | yes | yes | **open** |
| cmpFID | yes | yes | **open** |
| CmpnUnspecified | yes | yes | **open** |
| Compare_Lower_String | yes | yes | **open** |
| Compare_NSAddresses | yes | yes | **open** |
| Compare_Server_With_Service | yes | yes | **open** |
| Compare_Upper_String | yes | yes | **open** |
| CompareMemberShip | yes | yes | **open** |
| ComparePosition | yes | yes | **open** |
| ComparePositionAttributes | yes | yes | **open** |
| comparfn | yes | yes | **open** |
| complete_handle_from_pathname | yes | yes | **open** |
| CompleteAccelTable | yes | yes | **open** |
| CompNameInAttrSequences | yes | yes | **open** |
| CompStringAttributesCaseI | yes | yes | **open** |
| compute_checksum | yes | yes | **open** |
| ComputePosition | yes | yes | **open** |
| ConnectToNextCHS | yes | yes | **open** |
| ConnectToNextCHServers | yes | yes | **open** |
| console_message | yes | yes | **open** |
| continuance_expiration | yes | yes | **open** |
| convert_access_entry_4to5 | yes | yes | checked (Filing 4 access set word) |
| convert_access_entry_5to4 | yes | yes | checked (Filing 4 access set word) |
| Convert_ASCII_TO_XCC |  | yes | **open** |
| convert_attribute_access_4to5 | yes | yes | **open** |
| convert_attribute_access_5to4 | yes | yes | **open** |
| convert_attribute_size_4to5 | yes | yes | checked (pages) |
| convert_attribute_size_5to4 | yes | yes | checked (pages, rounded up) |
| convert_attributes_4to5 | yes | yes | **open** |
| convert_attributes_5to4 | yes | yes | **open** |
| convert_buffer_to_cr | yes | yes | **open** |
| convert_buffer_to_lf | yes | yes | **open** |
| Convert_String_Pas_To_Blocks |  | yes | **open** |
| copy_block | yes |  | **open** |
| copy_data_file | yes | yes | **open** |
| copy_directory | yes | yes | **open** |
| copy_file | yes | yes | **open** |
| copy_string | yes | yes | **open** |
| CopyAttribute | yes | yes | **open** |
| CopyKnownAccessTypes | yes | yes | **open** |
| correct_key_parity | yes |  | **open** |
| cour_addr_req | yes | yes | **open** |
| cour_bdt_finish | yes | yes | **open** |
| cour_bdt_fork | yes | yes | **open** |
| cour_begin_passthru | yes | yes | **open** |
| cour_begin_passthru_when_idle | yes | yes | **open** |
| cour_client_request | yes | yes | **open** |
| cour_close_conn | yes | yes | **open** |
| cour_close_other_conns |  | yes | **open** |
| cour_del_value | yes | yes | **open** |
| cour_end_passthru | yes | yes | **open** |
| cour_enter_service | yes | yes | **open** |
| cour_establish_conn | yes | yes | **open** |
| cour_establish_service | yes | yes | **open** |
| cour_get_ret | yes | yes | **open** |
| cour_get_value | yes | yes | **open** |
| cour_handoff_fork | yes | yes | **open** |
| cour_open_fd | yes | yes | **open** |
| cour_poll_service | yes | yes | **open** |
| cour_quit_service | yes | yes | **open** |
| cour_raise | yes | yes | **open** |
| cour_raise_system_error |  | yes | **open** |
| cour_register_helper | yes | yes | **open** |
| cour_rem_addr_req |  | yes | **open** |
| cour_reset_uid | yes | yes | **open** |
| cour_retrieve_item | yes | yes | **open** |
| Cour_Retrieve_Item | yes | yes | **open** |
| cour_send_call | yes | yes | **open** |
| cour_send_call_get_ret | yes | yes | **open** |
| cour_send_noproc_return | yes | yes | **open** |
| cour_send_return | yes | yes | **open** |
| cour_server_countdown | yes | yes | **open** |
| cour_set_value | yes | yes | **open** |
| cour_special_handoff_fork |  | yes | **open** |
| cour_timer | yes | yes | **open** |
| CpynUnspecified | yes | yes | **open** |
| CrashSignalHandler | yes | yes | **open** |
| Create_Strong_Key_From_Pas |  | yes | **open** |
| Create_Strong_Service_Pas |  | yes | **open** |
| CreateEmptyAttrFile | yes | yes | **open** |
| CreateUserGroup | yes | yes | **open** |
| Deallocate | yes | yes | **open** |
| DebugAttributeSequence | yes | yes | **open** |
| decrement_bdt_count | yes | yes | **open** |
| decrypt_block | yes |  | **open** |
| DegradeLock | yes | yes | **open** |
| del_hblklist | yes |  | **open** |
| delete_attribute_file | yes | yes | **open** |
| delete_data_file | yes | yes | **open** |
| delete_directory | yes | yes | **open** |
| delete_file | yes | yes | **open** |
| delete_file0 | yes | yes | **open** |
| delete_file1 | yes | yes | **open** |
| DeleteEntry | yes | yes | **open** |
| DeleteEntryInAccelTable | yes | yes | **open** |
| DeleteEntryInternal | yes | yes | **open** |
| DeleteFileID | yes | yes | **open** |
| DeleteFileIDFromPath | yes | yes | **open** |
| DeleteFileInAccFile | yes | yes | **open** |
| DeleteMember | yes | yes | **open** |
| DeletePartiallyCreatedFiles | yes | yes | **open** |
| DeleteSingleEntry | yes | yes | **open** |
| DeleteSubTree | yes | yes | **open** |
| DeleteTree | yes | yes | **open** |
| deserialize_contents | yes | yes | **open** |
| deserialize_data_file | yes | yes | **open** |
| deserialize_directory | yes | yes | checked (directory content kept, children made) |
| deserialize_file | yes | yes | **open** |
| deserialize_main_file | yes | yes | **open** |
| DetachChildServer | yes | yes | **open** |
| DisplayAccessEntry | yes | yes | **open** |
| DisplayAccessList | yes | yes | **open** |
| DisplayAttribute | yes | yes | **open** |
| DisplayAttributeFile | yes | yes | **open** |
| DisplayAttributeInFile | yes | yes | **open** |
| DisplayAttributeSequence | yes | yes | **open** |
| DomainNameFromString | yes | yes | **open** |
| DummyLinkerFooler | yes | yes | **open** |
| DuplicateAttribute | yes | yes | **open** |
| DuplicateAttrSequence | yes | yes | **open** |
| DuplicatePosition | yes | yes | **open** |
| ecb_decrypt | yes |  | **open** |
| ecb_decrypt_sequence | yes |  | **open** |
| ecb_encrypt | yes |  | **open** |
| ecb_encrypt_sequence | yes |  | **open** |
| encrypt_block | yes |  | **open** |
| EndRPCCheckPointAccelTable | yes | yes | **open** |
| endxnsuent | yes | yes | **open** |
| enumerate_directory | yes | yes | **open** |
| equal_fid | yes | yes | **open** |
| equal_inode | yes | yes | **open** |
| equal_verifier | yes | yes | **open** |
| etext | yes |  | **open** |
| EvalBoolAgainstBoolAttr | yes | yes | **open** |
| EvalBooleanOp | yes | yes | **open** |
| EvalCardAgainstCardAttr | yes | yes | **open** |
| EvalDateAgainstDateAttr | yes | yes | **open** |
| EvalLongCaAgainstLongCaAttr | yes | yes | **open** |
| EvalLongCardinalOp | yes | yes | **open** |
| EvalPosAgainstPosAttr | yes | yes | **open** |
| EvalStringAgainstCHNameAttr | yes | yes | **open** |
| EvalStringAgainstStringAttr | yes | yes | **open** |
| EvalStringOp | yes | yes | **open** |
| EvaluateFilter | yes | yes | **open** |
| EvaluateFilterLeafNode | yes | yes | **open** |
| evalue_date_filter | yes | yes | **open** |
| evalue_filter | yes | yes | **open** |
| evalue_name_filter | yes | yes | **open** |
| evalue_position_filter | yes | yes | **open** |
| evalue_type_filter | yes | yes | **open** |
| evalue_version_filter | yes | yes | **open** |
| EvalVersionAgainstVersionAttr | yes | yes | **open** |
| ExistInAccelTable | yes | yes | **open** |
| Expand_DomainName | yes | yes | **open** |
| expand_hp | yes |  | **open** |
| Expand_Name | yes | yes | **open** |
| ExpandDefaultedAccessListAttr | yes | yes | checked (defaulted lists shown expanded) |
| ExpandUnixPath | yes | yes | **open** |
| ExtractAttributeFromSequence | yes | yes | **open** |
| FetchExtAttribute | yes | yes | **open** |
| FileDate | yes | yes | **open** |
| FileDirName | yes | yes | **open** |
| FileIDToAttr | yes | yes | **open** |
| FileNameFromPathname | yes | yes | **open** |
| FileUnique | yes | yes | **open** |
| FileUnique2 |  | yes | **open** |
| Filing4_ChangeAttributes | yes |  | **open** |
| Filing4_ChangeAttributes_Server |  | yes | **open** |
| Filing4_ChangeAttributes_Stub |  | yes | **open** |
| Filing4_ChangeControls | yes |  | **open** |
| Filing4_ChangeControls_Server |  | yes | **open** |
| Filing4_ChangeControls_Stub |  | yes | **open** |
| Filing4_Close | yes |  | **open** |
| Filing4_Close_Server |  | yes | **open** |
| Filing4_Close_Stub |  | yes | **open** |
| Filing4_Continue | yes |  | **open** |
| Filing4_Continue_Server |  | yes | **open** |
| Filing4_Continue_Stub |  | yes | **open** |
| Filing4_Copy | yes |  | **open** |
| Filing4_Copy_Server |  | yes | **open** |
| Filing4_Copy_Stub |  | yes | **open** |
| Filing4_Create | yes |  | **open** |
| Filing4_Create_Server |  | yes | **open** |
| Filing4_Create_Stub |  | yes | **open** |
| Filing4_Delete | yes |  | **open** |
| Filing4_Delete_Server |  | yes | **open** |
| Filing4_Delete_Stub |  | yes | **open** |
| Filing4_Deserialize | yes |  | **open** |
| Filing4_Deserialize_Server |  | yes | **open** |
| Filing4_Deserialize_Stub |  | yes | **open** |
| Filing4_Find | yes |  | **open** |
| Filing4_Find_Server |  | yes | **open** |
| Filing4_Find_Stub |  | yes | **open** |
| Filing4_GetAttributes | yes |  | **open** |
| Filing4_GetAttributes_Server |  | yes | **open** |
| Filing4_GetAttributes_Stub |  | yes | **open** |
| Filing4_GetControls | yes |  | **open** |
| Filing4_GetControls_Server |  | yes | **open** |
| Filing4_GetControls_Stub |  | yes | **open** |
| Filing4_List | yes |  | **open** |
| Filing4_List_Server |  | yes | **open** |
| Filing4_List_Stub |  | yes | **open** |
| Filing4_Logoff | yes |  | **open** |
| Filing4_Logoff_Server |  | yes | **open** |
| Filing4_Logoff_Stub |  | yes | **open** |
| Filing4_Logon | yes |  | **open** |
| Filing4_Logon_Server |  | yes | **open** |
| Filing4_Logon_Stub |  | yes | **open** |
| Filing4_Move | yes |  | **open** |
| Filing4_Move_Server |  | yes | **open** |
| Filing4_Move_Stub |  | yes | **open** |
| Filing4_Open | yes |  | **open** |
| Filing4_Open_Server |  | yes | **open** |
| Filing4_Open_Stub |  | yes | **open** |
| Filing4_Replace | yes |  | **open** |
| Filing4_Replace_Server |  | yes | **open** |
| Filing4_Replace_Stub |  | yes | **open** |
| Filing4_ReplaceBytes | yes |  | **open** |
| Filing4_ReplaceBytes_Server |  | yes | **open** |
| Filing4_ReplaceBytes_Stub |  | yes | **open** |
| Filing4_Retrieve | yes |  | **open** |
| Filing4_Retrieve_Server |  | yes | **open** |
| Filing4_Retrieve_Stub |  | yes | **open** |
| Filing4_RetrieveBytes | yes |  | **open** |
| Filing4_RetrieveBytes_Server |  | yes | **open** |
| Filing4_RetrieveBytes_Stub |  | yes | **open** |
| Filing4_Serialize | yes |  | **open** |
| Filing4_Serialize_Server |  | yes | **open** |
| Filing4_Serialize_Stub |  | yes | **open** |
| Filing4_Server |  | yes | **open** |
| Filing4_Store | yes |  | **open** |
| Filing4_Store_Server |  | yes | **open** |
| Filing4_Store_Stub |  | yes | **open** |
| Filing4_UnifyAccessLists | yes |  | **open** |
| Filing4_UnifyAccessLists_Server |  | yes | **open** |
| Filing4_UnifyAccessLists_Stub |  | yes | **open** |
| FillupStrWithChsName | yes | yes | **open** |
| FilterAttrSequence | yes | yes | **open** |
| FilterInAccelerator | yes | yes | **open** |
| FilterToFilterLeaveNode | yes | yes | **open** |
| find_address | yes | yes | **open** |
| Find_CHS_CB_From_NSAddress | yes | yes | **open** |
| Find_CHServer_CB_From_Name | yes | yes | **open** |
| Find_Domain_CB | yes | yes | **open** |
| find_if_is_directory | yes | yes | **open** |
| Find_Organization_CB | yes | yes | **open** |
| find_recursive_enumeration | yes | yes | **open** |
| Find_Server_CB_From_Name | yes | yes | **open** |
| Find_Server_CB_From_NSAddress | yes | yes | **open** |
| Find_Service_CB_From_Name | yes | yes | **open** |
| Find_Service_CB_From_NSAddress | yes | yes | **open** |
| FindAccelTable | yes | yes | **open** |
| FindEntryInAccelTable | yes | yes | **open** |
| FindVersionNumber |  | yes | **open** |
| FlushAndClose | yes | yes | **open** |
| found_file | yes | yes | **open** |
| Free_CHServer_CB | yes | yes | **open** |
| free_context | yes | yes | read (frees the context's file locks (free_file_locks)) |
| Free_Domain_CB | yes | yes | **open** |
| free_file_locks | yes | yes | **open** |
| Free_Organization_CB | yes | yes | **open** |
| Free_Server_CB | yes | yes | **open** |
| Free_Service_CB | yes | yes | **open** |
| FreeExtAttributes | yes | yes | **open** |
| FreeFilterNode | yes | yes | **open** |
| FreeFilterTree | yes | yes | **open** |
| freehblk | yes |  | **open** |
| from_external_handle | yes | yes | **open** |
| fs_alloc_stats | yes | yes | **open** |
| fs_bdt_read_end | yes |  | **open** |
| fs_bdt_read_fill_buffer | yes |  | **open** |
| fs_bdt_read_init | yes |  | **open** |
| fs_bdt_write_end | yes |  | **open** |
| fs_bdt_write_flush_buffer | yes |  | **open** |
| fs_bdt_write_init | yes |  | **open** |
| FS_ChangeAttributes | yes | yes | checked (unchanged name/version dropped, rights, fileInUse, childrenUniquelyNamed) |
| FS_ChangeControls | yes | yes | checked (only the named controls change; promote/degrade fileInUse; invalid lock and access rebuild not copied) |
| FS_Close | yes | yes | checked (temporary file deleted) |
| FS_Continue | yes | yes | checked (600 s) |
| FS_Copy | yes | yes | checked (read on subtree, add on destination, modified/read/temporary/version) |
| fs_cour_bdt_read | yes |  | **open** |
| fs_cour_bdt_write | yes |  | **open** |
| FS_Create | yes | yes | checked (forbidden, add on directory) |
| FS_Delete | yes | yes | checked (write on file, remove on parent, fileInUse) |
| FS_Deserialize | yes | yes | read (forbidden, add; serialized format not compared yet) |
| FS_Find | yes | yes | checked (read on directory) |
| FS_GetAttributes | yes | yes | checked (read on file or parent, defaulted lists expanded) |
| FS_GetControls | yes | yes | checked (access control = caller's rights) |
| FS_List | yes | yes | checked (read on directory, immediate only, unreadable subdirectories skipped) |
| FS_Logoff | yes | yes | checked (check_session, free_context (locks only); temporaries stay) |
| FS_Logon | yes | yes | checked (unknown volume serviceUnavailable; strong verifier 36000 s, ticks+1 returned (carry into time)) |
| FS_Move | yes | yes | checked (fileInUse, rights, loop) |
| FS_Open | yes | yes | checked (missing fileID, directoryRequired, fileID/name/pathname order, locks fileInUse) |
| FS_Replace | yes | yes | checked (forbidden, immediate only, write, created and modified renewed, dataSize and checksum taken and dropped) |
| FS_ReplaceBytes | yes | yes | checked (immediate only, write, created and modified renewed; Filing 4 too, end of file 0x1FFFFFFF) |
| FS_Retrieve | yes | yes | checked (immediate only, read, LF to CR for text) |
| FS_RetrieveBytes | yes | yes | checked (immediate only, read, range unreasonable, fileDamaged; Filing 4 too, end of file 0x1FFFFFFF) |
| FS_Serialize | yes | yes | checked (subtree read first, null sink returns, each file share-locked, read marked) |
| fs_stat | yes | yes | **open** |
| FS_Store | yes | yes | checked (forbidden, immediate only, add on directory) |
| fs_strtok | yes | yes | **open** |
| FS_UnifyAccessLists | yes | yes | checked (descendants defaulted) |
| garbage_collect_contexts | yes | yes | **open** |
| GarbageCollectEntry | yes | yes | **open** |
| gc_free | yes |  | **open** |
| gc_init | yes |  | **open** |
| gc_malloc | yes |  | **open** |
| gc_malloc_atomic | yes |  | **open** |
| gc_printf | yes |  | **open** |
| gc_realloc | yes |  | **open** |
| gcollect | yes |  | **open** |
| get_attribute_in_sequence_from_type | yes | yes | **open** |
| get_auth_err_msg | yes | yes | **open** |
| get_auth_pblm_msg | yes | yes | **open** |
| get_bdt_segment | yes | yes | **open** |
| get_children_uniquely_named_attributes | yes | yes | **open** |
| Get_CHS_Members | yes | yes | **open** |
| get_created_attributes | yes | yes | **open** |
| get_current_sp | yes |  | **open** |
| get_data_filename | yes | yes | checked (directory content in .XNSDirContent (Drongo .xns-content)) |
| get_default_access_list_attributes | yes | yes | **open** |
| get_default_checksum_attributes | yes | yes | **open** |
| get_default_is_temporaty_attributes | yes | yes | **open** |
| get_default_type_attributes | yes | yes | **open** |
| get_des_key_block | yes |  | **open** |
| get_directory_name | yes | yes | **open** |
| get_distinguished_name | yes | yes | **open** |
| get_file_handle | yes | yes | **open** |
| get_filed_attributes | yes | yes | **open** |
| get_handle_from_fid | yes | yes | **open** |
| get_is_directory | yes | yes | **open** |
| get_max_filename_length | yes | yes | **open** |
| get_modification_attributes | yes | yes | **open** |
| get_name | yes | yes | **open** |
| get_null_handle | yes | yes | **open** |
| get_null_read_attributes | yes | yes | **open** |
| get_null_subtreesizelimit_attributes | yes | yes | **open** |
| get_ordering_attributes | yes | yes | **open** |
| get_position_attributes | yes | yes | **open** |
| get_read_attributes | yes | yes | **open** |
| get_service_root | yes | yes | **open** |
| get_strong_verifier | yes |  | **open** |
| get_tty | yes | yes | **open** |
| get_unix_pathname | yes | yes | **open** |
| get_version | yes | yes | **open** |
| Get_XNS_User | yes | yes | **open** |
| GetAccelTable | yes | yes | **open** |
| GetAccessType | yes | yes | **open** |
| GetAllAttributes | yes | yes | **open** |
| GetAllExtAttributes | yes | yes | **open** |
| GetAllUnixFileAttributes | yes | yes | **open** |
| GetAttrFileSize | yes | yes | **open** |
| GetAttribute | yes | yes | **open** |
| GetAttributesInAccelTable | yes | yes | **open** |
| GetAttrInSequence | yes | yes | **open** |
| GetAttrInSequence0 | yes | yes | **open** |
| GetAttrInSequence1 | yes | yes | **open** |
| GetCalsType | yes | yes | **open** |
| GetChildrenCount | yes | yes | **open** |
| GetContextAccessRights | yes | yes | **open** |
| GetCurrentUser | yes | yes | **open** |
| GetDataFile | yes | yes | checked (directory content file) |
| GetDirectoryTable | yes | yes | **open** |
| GetEmptyAttributeSequence | yes | yes | **open** |
| GetEntryPosition | yes | yes | **open** |
| GetExplicitAccessList | yes | yes | **open** |
| GetExtAttribute | yes | yes | **open** |
| GetFIDkeyFromUnixPath | yes | yes | **open** |
| GetFileDrawer | yes | yes | **open** |
| GetFileIDFromUnixPath | yes | yes | **open** |
| GetFileIDFromUnixPathInternal | yes | yes | **open** |
| GetFileRandomDiscr | yes | yes | **open** |
| GetFilterAttributes | yes | yes | **open** |
| GetFilterAttributeTypes | yes | yes | **open** |
| GetFirstPosition | yes | yes | **open** |
| GetFsSharedMemID | yes | yes | **open** |
| GetGlobalChildrenCount | yes | yes | **open** |
| GetHashKey |  | yes | **open** |
| GetHighestVersion | yes | yes | **open** |
| GetHighestVersionFromPath | yes | yes | **open** |
| GetID | yes | yes | **open** |
| GetLastModifiedTime | yes | yes | **open** |
| GetLastPosition | yes | yes | **open** |
| GetLimitFromNode | yes | yes | **open** |
| GetLowestVersion | yes | yes | **open** |
| GetLowestVersionFromPath | yes | yes | **open** |
| GetMainServersCount | yes | yes | **open** |
| GetMidPosition | yes | yes | **open** |
| GetMultiAttributes | yes | yes | **open** |
| GetMultiExtAttributes | yes | yes | **open** |
| GetMultiUnixFileAttributes | yes | yes | **open** |
| GetNameVersion | yes | yes | **open** |
| GetNbOfSharedLocks | yes | yes | **open** |
| GetNbOfSubFilesUsed | yes | yes | **open** |
| GetNbOfUses | yes | yes | **open** |
| GetNetworkAddress | yes | yes | **open** |
| GetNumberOfChildren | yes | yes | **open** |
| GetOperationLogSize | yes | yes | **open** |
| GetOrderingAttr | yes | yes | **open** |
| GetOrderingType | yes | yes | **open** |
| GetParent | yes | yes | **open** |
| GetParentName | yes | yes | **open** |
| GetPathFromNode | yes | yes | **open** |
| GetPidsCount | yes | yes | **open** |
| GetPositionInAccelTable | yes | yes | **open** |
| GetSerAttributes | yes | yes | checked (kept/dropped attributes (serial::KEPT, DROPPED)) |
| GetSerInterpretedAttributes | yes | yes | **open** |
| GetSizeFromNode | yes | yes | **open** |
| GetSizeLimit | yes | yes | **open** |
| GetStoredSize | yes | yes | **open** |
| GetSubtreeSizeFromAttr | yes | yes | **open** |
| GetSubtreeSizeFromFile | yes | yes | **open** |
| getunix_name | yes | yes | **open** |
| getunix_name_NoClose | yes | yes | **open** |
| getunix_name_real | yes | yes | **open** |
| GetUnixEquivalentUser | yes | yes | **open** |
| GetUnixErrMsg | yes | yes | **open** |
| GetUnixFile_type | yes | yes | **open** |
| GetUnixFileAttribute | yes | yes | **open** |
| GetUnixFileFromXnsName | yes | yes | **open** |
| GetUnixPathFromFileID | yes | yes | **open** |
| GetVersion | yes | yes | **open** |
| getXNSuser | yes | yes | **open** |
| getxnsuser_ent | yes | yes | **open** |
| grab_context | yes | yes | **open** |
| Hash_Pas |  | yes | **open** |
| hashpass | yes | yes | **open** |
| hex_val | yes | yes | **open** |
| HighestVersion | yes | yes | **open** |
| holdsigs | yes |  | **open** |
| iGetNbOfSharedLocks | yes | yes | **open** |
| iGetNbOfSubFilesUsed | yes | yes | **open** |
| iGetNbOfUses | yes | yes | **open** |
| iIsExclusivelyLocked | yes | yes | **open** |
| increment_bdt_count_and_fork | yes | yes | **open** |
| Init_CHServers | yes | yes | **open** |
| init_context | yes | yes | **open** |
| init_context_area | yes | yes | **open** |
| Init_Domains | yes | yes | **open** |
| init_file_handle | yes | yes | **open** |
| init_hblklist | yes |  | **open** |
| init_multi_calls | yes | yes | **open** |
| Init_Organizations | yes | yes | **open** |
| Init_Servers | yes | yes | **open** |
| Init_Services | yes | yes | **open** |
| init_size_map | yes |  | **open** |
| InitAccelTable | yes | yes | **open** |
| InitAccess | yes | yes | **open** |
| InitContextLockFlags | yes | yes | **open** |
| InitializeScavLog | yes | yes | **open** |
| InitilizeOpLog | yes | yes | **open** |
| InitPidsArray | yes | yes | **open** |
| InsertEntryAfter | yes | yes | **open** |
| InsertEntryBefore | yes | yes | **open** |
| InsertEntryByDate | yes | yes | **open** |
| InsertEntryByName | yes | yes | **open** |
| InsertEntryByPosition | yes | yes | **open** |
| InsertEntryInTable | yes | yes | **open** |
| interprete_authentication_error | yes | yes | **open** |
| interprete_authentication_problem | yes | yes | **open** |
| interprete_controls | yes | yes | checked (defaults lock none, timeout 20, all access; invalid lock or access type ControlValueError [illegal, type]) |
| interprete_file_attributes_for_store | yes | yes | checked (unique names, missing name, limit) |
| interprete_scope | yes | yes | **open** |
| invisible_file_p | yes | yes | checked (.XNSDirContent and attribute files are no children (tree::is_clutter)) |
| iRenameHandles | yes | yes | **open** |
| is_correct_login | yes |  | **open** |
| is_current_context_locked | yes | yes | **open** |
| is_failure | yes | yes | **open** |
| Is_Member | yes | yes | **open** |
| is_not_failure | yes | yes | **open** |
| is_not_success | yes | yes | **open** |
| is_service_root | yes | yes | **open** |
| is_success | yes | yes | **open** |
| is_symbolic_link | yes | yes | **open** |
| is_type | yes | yes | **open** |
| is_unix_directory | yes | yes | **open** |
| IsAccessTypeKnown | yes | yes | **open** |
| isalnum | yes |  | **open** |
| isalpha | yes |  | **open** |
| isascii | yes |  | **open** |
| iscntrl | yes |  | **open** |
| isdigit | yes |  | **open** |
| IsExclusivelyLocked | yes | yes | **open** |
| IsExplicitName | yes | yes | **open** |
| isExtAttr | yes | yes | **open** |
| IsFsSharedMemIDValid | yes | yes | **open** |
| isgraph | yes |  | **open** |
| islower | yes |  | **open** |
| IsMasterKey | yes | yes | **open** |
| IsMediumFull | yes | yes | **open** |
| IsMember | yes | yes | **open** |
| IsMember_NoAlias | yes | yes | **open** |
| IsMemberOfGroup | yes | yes | **open** |
| IsMembershipCacheEntry | yes | yes | **open** |
| IsNullCompInChName | yes | yes | **open** |
| IsNullCompInChNameStr | yes | yes | **open** |
| isprint | yes |  | **open** |
| ispunct | yes |  | **open** |
| isspace | yes |  | **open** |
| isupper | yes |  | **open** |
| IsUserAttrType | yes | yes | **open** |
| IsVolumeOnline | yes | yes | **open** |
| isxdigit | yes |  | **open** |
| IsXnsAsciiFile | yes | yes | checked (type text: LF to CR on the way out) |
| ItemToString | yes | yes | **open** |
| l_allfeat | yes | yes | **open** |
| l_any_set | yes | yes | **open** |
| l_asc_date | yes | yes | **open** |
| l_basic_conn | yes | yes | **open** |
| l_bin_date | yes | yes | **open** |
| l_br | yes | yes | **open** |
| l_check | yes | yes | **open** |
| l_checkoff | yes | yes | **open** |
| l_cksum_ok | yes | yes | **open** |
| l_clr_rcv_queue |  | yes | **open** |
| l_conn_msg | yes | yes | **open** |
| l_connect | yes | yes | **open** |
| l_connect_port |  | yes | **open** |
| l_crypt | yes | yes | **open** |
| l_date | yes | yes | **open** |
| l_extract_date | yes | yes | **open** |
| l_featon | yes | yes | **open** |
| l_get_cksum | yes | yes | **open** |
| l_get_date | yes | yes | **open** |
| l_get_id | yes | yes | **open** |
| l_get_k_ver | yes |  | **open** |
| l_get_lfile |  | yes | **open** |
| l_get_port |  | yes | **open** |
| l_getattr | yes | yes | **open** |
| l_getattr_init | yes | yes | **open** |
| l_getexp | yes | yes | **open** |
| l_getid_type | yes |  | **open** |
| l_handshake | yes | yes | **open** |
| l_hbs | yes | yes | **open** |
| l_host | yes | yes | **open** |
| l_init_file | yes | yes | **open** |
| l_int_month | yes | yes | **open** |
| l_k_check | yes |  | **open** |
| l_kern_peek | yes |  | **open** |
| l_key | yes | yes | **open** |
| l_lfclose |  | yes | **open** |
| l_lfgets |  | yes | **open** |
| l_lfseek |  | yes | **open** |
| l_master_list | yes |  | **open** |
| l_master_list_lfp |  | yes | **open** |
| l_modify | yes | yes | **open** |
| l_movelong | yes | yes | **open** |
| l_msg_cksum | yes | yes | **open** |
| l_msgrdy | yes | yes | **open** |
| l_open_file | yes | yes | **open** |
| l_parse_feature_line | yes | yes | **open** |
| l_parse_server_line | yes | yes | **open** |
| l_rcvheart | yes | yes | **open** |
| l_rcvmsg | yes | yes | **open** |
| l_rcvmsg_type |  | yes | **open** |
| l_read_lfile |  | yes | **open** |
| l_select_one | yes | yes | **open** |
| l_sndmsg | yes | yes | **open** |
| l_start_ok | yes | yes | **open** |
| l_str_crypt | yes | yes | **open** |
| l_str_dcrypt | yes | yes | **open** |
| l_string_key | yes | yes | **open** |
| l_upgrade_feat | yes | yes | **open** |
| l_zinit | yes | yes | **open** |
| lis_getunitid |  | yes | **open** |
| lm_auth_data | yes | yes | **open** |
| lm_check | yes | yes | **open** |
| lm_checkout | yes | yes | **open** |
| lm_disconn | yes | yes | **open** |
| lm_display | yes | yes | **open** |
| lm_errstring | yes | yes | **open** |
| lm_flush_config | yes | yes | **open** |
| lm_get_config | yes | yes | **open** |
| lm_gethostid | yes |  | **open** |
| lm_getid_type |  | yes | **open** |
| lm_hostname | yes | yes | **open** |
| lm_idle | yes | yes | **open** |
| lm_init | yes | yes | **open** |
| lm_lic_where | yes | yes | **open** |
| lm_master_list |  | yes | **open** |
| lm_next_conf | yes | yes | **open** |
| lm_perror | yes | yes | **open** |
| lm_set_attr | yes | yes | **open** |
| lm_setup | yes | yes | **open** |
| lm_status | yes | yes | **open** |
| lm_test_conf | yes | yes | **open** |
| lm_timer | yes | yes | **open** |
| lm_username | yes | yes | **open** |
| load_configuration_file | yes | yes | **open** |
| local_address | yes | yes | **open** |
| local_address_with_net | yes | yes | **open** |
| lock_allocation_table | yes | yes | **open** |
| lock_context | yes | yes | **open** |
| lock_context_and_allocation | yes | yes | **open** |
| lock_father | yes | yes | **open** |
| lock_file_locks | yes | yes | **open** |
| LockFile | yes | yes | **open** |
| LongCardinalToAttr | yes | yes | **open** |
| Lookup_CHServers_Address | yes | yes | **open** |
| Lookup_WellKnown_CHServers | yes | yes | **open** |
| LookupDistinguishedName | yes | yes | **open** |
| LookupServiceRoot | yes | yes | **open** |
| lowercase | yes | yes | **open** |
| lowercasen | yes | yes | **open** |
| LowestVersion | yes | yes | **open** |
| lu_getdtablesize |  | yes | **open** |
| lu_gethostid |  | yes | **open** |
| main | yes | yes | **open** |
| make_control_sequence | yes | yes | **open** |
| MakeAttributesWithTypes | yes | yes | **open** |
| MakeAuth1SimCredsVer | yes | yes | **open** |
| MakeDataFileName | yes | yes | **open** |
| MakeDirectoryName | yes | yes | **open** |
| MakeEntryFromAttributes | yes | yes | **open** |
| MakeEntryFromFile | yes | yes | **open** |
| MakeFileName | yes | yes | **open** |
| MakeLocalAddressString | yes | yes | **open** |
| MakeOplogPath | yes | yes | **open** |
| MakeScavLogPath | yes | yes | **open** |
| MakeSimCredsAndVer | yes | yes | **open** |
| MakeSimCredsVer | yes | yes | **open** |
| MakeSimpleCredsAndVerifier | yes | yes | **open** |
| MakeStrongCredsAndVerifier | yes |  | **open** |
| MakeUnixName | yes | yes | **open** |
| MakeVersion | yes | yes | **open** |
| mark | yes |  | **open** |
| mark_all | yes |  | **open** |
| mark_regs | yes |  | **open** |
| mark_roots | yes |  | **open** |
| MaskPosition | yes | yes | **open** |
| match | yes | yes | **open** |
| MemberFromString | yes | yes | **open** |
| MembershipCacheMaint | yes | yes | **open** |
| MergeAttributeSequences | yes | yes | **open** |
| MergeAttrSeqsAndClear | yes | yes | **open** |
| MidPosWithEnd | yes | yes | **open** |
| MidPosWithStart | yes | yes | **open** |
| NameFromString | yes | yes | **open** |
| new_hblk | yes |  | **open** |
| new_local_address | yes | yes | **open** |
| NewPositionForEntry | yes | yes | **open** |
| NullAttribute | yes | yes | **open** |
| OpenFIDtable | yes | yes | **open** |
| OrderingToAttr | yes | yes | **open** |
| our_bdt_read_abort |  | yes | **open** |
| our_bdt_read_end |  | yes | **open** |
| our_bdt_read_fill_buffer |  | yes | **open** |
| our_bdt_read_init |  | yes | **open** |
| our_bdt_write_abort |  | yes | **open** |
| our_bdt_write_end |  | yes | **open** |
| our_bdt_write_flush_buffer |  | yes | **open** |
| our_bdt_write_init |  | yes | **open** |
| our_cour_bdt_read |  | yes | **open** |
| our_cour_bdt_write |  | yes | **open** |
| pass_filter | yes | yes | **open** |
| PassFilter | yes | yes | **open** |
| password_prompt | yes | yes | **open** |
| PositionToAttr | yes | yes | **open** |
| PositionUnavailableError | yes | yes | **open** |
| PreAllocateAccelFileSeq | yes | yes | **open** |
| PrefixSpecialChars |  | yes | **open** |
| PreForkCheckPointAccelTable | yes | yes | **open** |
| Print_Bytes |  | yes | **open** |
| Print_Bytes_Bit |  | yes | **open** |
| Print_Bytes_Decimal |  | yes | **open** |
| Print_Bytes_Octal |  | yes | **open** |
| PrintAccelTable | yes | yes | **open** |
| printbytes | yes | yes | **open** |
| PrintDirTable | yes | yes | **open** |
| PrintEntry | yes | yes | **open** |
| PrintProperties | yes | yes | **open** |
| PrintStringName | yes | yes | **open** |
| Process_Clr3_ErrorCodes | yes | yes | **open** |
| ProcessDirChildren | yes | yes | **open** |
| ProcessSimpleAuth | yes | yes | read (Auth service check, distinguished name) |
| ProcessStrongAuth | yes | yes | checked (credentialsExpired, verifierExpired past-only, reply verifier) |
| PromoteLock | yes | yes | **open** |
| PropagateSubtreeChanges | yes | yes | **open** |
| PurgeAccelTable | yes | yes | **open** |
| put_attributes | yes | yes | checked (the attribute sequence) |
| put_contents | yes | yes | checked (content in segments, text LF to CR, last byte flag; symbolic link null (not copied)) |
| put_last_attribute_sequence | yes | yes | **open** |
| put_last_segment | yes | yes | **open** |
| put_mark_stack_bottom | yes |  | **open** |
| put_null_contents | yes | yes | checked (empty last segment, TRUE) |
| put_number_of_children | yes | yes | checked (CARDINAL after the content) |
| put_segment | yes | yes | **open** |
| put_version_in_handle | yes | yes | **open** |
| raise | yes |  | **open** |
| read_filter | yes | yes | **open** |
| ReadAccelFile | yes | yes | **open** |
| ReadAttributeFile | yes | yes | **open** |
| ReadAttributeFilei | yes | yes | **open** |
| ReadAttrPrtDebugInfo | yes | yes | **open** |
| ReadEntry | yes | yes | **open** |
| real_text_file_p | yes | yes | **open** |
| reclaim | yes |  | **open** |
| RecordChildPid | yes | yes | **open** |
| RecordMainServerPid | yes | yes | **open** |
| RecordPid | yes | yes | **open** |
| recursive_enumeration | yes | yes | **open** |
| register_file | yes | yes | **open** |
| RejectErrorToString |  | yes | **open** |
| release | yes | yes | **open** |
| release_context_locks | yes | yes | **open** |
| ReleaseAllContextsLocks | yes | yes | **open** |
| ReleaseExclusiveImplicitLock | yes | yes | **open** |
| ReleaseExclusiveLock | yes | yes | **open** |
| ReleaseSharedImplicitLock | yes | yes | **open** |
| ReleaseSharedLock | yes | yes | **open** |
| remote_address | yes | yes | **open** |
| RemoveAttributeFromSequence | yes | yes | **open** |
| RemoveEntry | yes | yes | **open** |
| RemoveNullAttributesFromSequence | yes | yes | **open** |
| RenameHandles | yes | yes | **open** |
| reset_continuance_timer | yes | yes | **open** |
| ResetFIDInconsistent | yes | yes | **open** |
| ResetLogAndFree | yes | yes | **open** |
| restore_context | yes | yes | **open** |
| restore_current_context | yes | yes | **open** |
| ReturnAccessError | yes | yes | **open** |
| ReturnArgumentError | yes | yes | **open** |
| ReturnAttributeTypeError | yes | yes | **open** |
| ReturnAttributeValueError | yes | yes | **open** |
| ReturnAuthenticationError | yes | yes | **open** |
| ReturnConnectionError | yes | yes | **open** |
| ReturnControlTypeError | yes | yes | **open** |
| ReturnControlValueError | yes | yes | **open** |
| ReturnHandleError | yes | yes | **open** |
| ReturnInsertionError | yes | yes | **open** |
| ReturnNoSuchProcedureValueError | yes | yes | **open** |
| ReturnRangeError | yes | yes | **open** |
| ReturnScopeTypeError | yes | yes | **open** |
| ReturnScopeValueError | yes | yes | **open** |
| ReturnServiceError | yes | yes | **open** |
| ReturnSessionError | yes | yes | **open** |
| ReturnSpaceError | yes | yes | **open** |
| ReturnTransferError | yes | yes | **open** |
| ReturnUndefinedError | yes | yes | **open** |
| RPC_End_CleanUp | yes | yes | **open** |
| RPC_Start | yes | yes | **open** |
| rpc_Timeout | yes | yes | **open** |
| save_regs_in_stack | yes |  | **open** |
| SaveAccelTable | yes | yes | **open** |
| SaveExtAttributes | yes | yes | **open** |
| SaveFsSharedMemID | yes | yes | **open** |
| Search_For_Member |  | yes | **open** |
| SegViolationSignalHandler | yes | yes | **open** |
| send_attributes | yes | yes | **open** |
| serialize_file | yes | yes | checked (attributes, content (dir: .XNSDirContent or null), children count; read marked) |
| server_Filing4_ChangeAttributes | yes |  | **open** |
| server_Filing4_ChangeControls | yes |  | **open** |
| server_Filing4_Close | yes |  | **open** |
| server_Filing4_Continue | yes |  | **open** |
| server_Filing4_Copy | yes |  | **open** |
| server_Filing4_Create | yes |  | **open** |
| server_Filing4_Delete | yes |  | **open** |
| server_Filing4_Deserialize | yes |  | **open** |
| server_Filing4_establish_another | yes | yes | **open** |
| server_Filing4_Find | yes |  | **open** |
| server_Filing4_GetAttributes | yes |  | **open** |
| server_Filing4_GetControls | yes |  | **open** |
| server_Filing4_List | yes |  | **open** |
| server_Filing4_Logoff | yes |  | **open** |
| server_Filing4_Logon | yes |  | **open** |
| server_Filing4_Move | yes |  | **open** |
| server_Filing4_Open | yes |  | **open** |
| server_Filing4_Replace | yes |  | **open** |
| server_Filing4_ReplaceBytes | yes |  | **open** |
| server_Filing4_Retrieve | yes |  | **open** |
| server_Filing4_RetrieveBytes | yes |  | **open** |
| server_Filing4_Serialize | yes |  | **open** |
| server_Filing4_Store | yes |  | **open** |
| server_Filing4_UnifyAccessLists | yes |  | **open** |
| ServerExit | yes | yes | **open** |
| ServerStart | yes | yes | **open** |
| set_access_to_defaulted | yes | yes | checked (UnifyAccessLists) |
| Set_CHS_Address | yes | yes | **open** |
| set_continuance_timer | yes | yes | **open** |
| set_des_key_block | yes |  | **open** |
| set_des_password | yes |  | **open** |
| set_filedate_from_xns | yes | yes | **open** |
| set_key | yes |  | **open** |
| Set_String_To_Lowercase | yes | yes | **open** |
| SetAccessType | yes | yes | **open** |
| SetExclusiveImplicitLock | yes | yes | **open** |
| SetExclusiveLock | yes | yes | **open** |
| SetFIDInconsistent | yes | yes | **open** |
| SetFileModeBit | yes | yes | **open** |
| SetGroupExecBit | yes | yes | **open** |
| SetNodeLimit | yes | yes | **open** |
| SetNodePath | yes | yes | **open** |
| SetNodeSize | yes | yes | **open** |
| SetSharedImplicitLock | yes | yes | **open** |
| SetSharedLock | yes | yes | **open** |
| SetSizeLimit | yes | yes | **open** |
| SetWorldExecBit | yes | yes | **open** |
| setxnsuent | yes | yes | **open** |
| ShiftAttrSeq | yes | yes | **open** |
| ShowHostAddress | yes | yes | **open** |
| ShowService | yes | yes | **open** |
| SigChildSignalHandler | yes | yes | **open** |
| simple_directory_recursion | yes | yes | **open** |
| SortAccelTable | yes | yes | **open** |
| start | yes |  | **open** |
| StopServiceSignalHandler_Child | yes | yes | **open** |
| StopServiceSignalHandler_MainServer | yes | yes | **open** |
| StoreAccelTable | yes | yes | **open** |
| str_to_bin | yes | yes | **open** |
| strcmpci | yes | yes | **open** |
| string_to_property | yes | yes | **open** |
| StringFromName | yes | yes | **open** |
| StringToAttr | yes | yes | **open** |
| StringToItem | yes | yes | **open** |
| stringtotype | yes | yes | **open** |
| strinsert | yes | yes | **open** |
| StripUnixPath | yes | yes | **open** |
| strong_key_does_not_exists | yes | yes | **open** |
| strtolower | yes | yes | **open** |
| strtoupper | yes | yes | **open** |
| SubtractRootSizes | yes | yes | **open** |
| SubtreeSizeUtility | yes | yes | **open** |
| sufficient_hb | yes |  | **open** |
| SuspiciousXnsNameInEntry | yes | yes | **open** |
| TableEntryFilename | yes | yes | **open** |
| TempAttrToOrdering | yes | yes | **open** |
| termset | yes | yes | **open** |
| TheOnlyPid | yes | yes | **open** |
| TimeStampCurrentContext | yes | yes | **open** |
| tl_mark | yes |  | **open** |
| tl_mark_all | yes |  | **open** |
| to_external_handle | yes | yes | **open** |
| toascii | yes |  | **open** |
| ToLower |  | yes | **open** |
| TPN_equal |  | yes | **open** |
| TraverseSTTree | yes | yes | **open** |
| typetostring | yes | yes | **open** |
| unix_raise | yes | yes | **open** |
| unix_to_xnstime | yes | yes | **open** |
| UnixToXnsName | yes | yes | **open** |
| UnixToXnsPathname | yes | yes | **open** |
| unlock_allocation_table | yes | yes | **open** |
| unlock_context | yes | yes | **open** |
| unlock_context_and_allocation | yes | yes | **open** |
| unlock_current_context | yes | yes | **open** |
| unlock_father | yes | yes | **open** |
| unlock_file_locks | yes | yes | **open** |
| UnMaskPosition | yes | yes | **open** |
| UnprefixSpecialChars |  | yes | **open** |
| UnsetFileModeBit | yes | yes | **open** |
| UnsetGroupExecBit | yes | yes | **open** |
| UnsetWorldExecBit | yes | yes | **open** |
| UpdateAccessFromEntry | yes | yes | **open** |
| UpdateAttributeFile | yes | yes | **open** |
| UpdateContextAccessRights | yes | yes | **open** |
| UpdateEntryInAccelTable | yes | yes | **open** |
| UpdateEntryPosition | yes | yes | **open** |
| UpdateMembershipCache | yes | yes | **open** |
| UpdateUnixPathForFileID | yes | yes | **open** |
| uppercase | yes | yes | **open** |
| uppercasen | yes | yes | **open** |
| user_prompt | yes | yes | **open** |
| UserMatches | yes | yes | **open** |
| UserToAttr | yes | yes | **open** |
| verifier_from_context | yes | yes | **open** |
| verifier_to_context | yes | yes | **open** |
| VerifyLicence |  | yes | **open** |
| WeLockedContext | yes | yes | **open** |
| WriteAttribute | yes | yes | **open** |
| xns_ctime | yes | yes | **open** |
| xns_to_unixtime | yes | yes | **open** |
| XNSCatFF00 | yes | yes | **open** |
| XnsToUnixPathname | yes | yes | **open** |
| XOR_64_Bit |  | yes | **open** |
| xor_block | yes |  | **open** |

## fileservice-fsadm5: File Service administration (SDS 14 fsadm5; SDS 12 fsadmin5 is stripped) (16/1008)

Drongo: src/exec/fs.rs, src/volumes.rs

| Function | SDS 12 | SDS 14 | Status |
|---|---|---|---|
| AccelFileName |  | yes | **open** |
| AccessListToAttr |  | yes | **open** |
| AccessListToAttr4 |  | yes | **open** |
| AccessListToAttr5 |  | yes | **open** |
| AccessRightsIndeterminate |  | yes | **open** |
| AccessRightsInsufficient |  | yes | **open** |
| AcquireExclusiveImplicitLock |  | yes | **open** |
| AcquireSharedImplicitLock |  | yes | **open** |
| add_attr_seq_in_sequence |  | yes | **open** |
| Add_DBS_SecondaryProperty |  | yes | **open** |
| AddAccelTable |  | yes | **open** |
| AddAccessEntry |  | yes | **open** |
| AddAllExtAttributes |  | yes | **open** |
| AddAttrInSequence |  | yes | **open** |
| addAttrSeqInPreallocSequence |  | yes | **open** |
| AddDesktopInSequence |  | yes | **open** |
| AddEntryChangeAttr |  | yes | **open** |
| AddEntryCopy |  | yes | **open** |
| AddEntryCreate |  | yes | **open** |
| AddEntryDelete |  | yes | **open** |
| AddEntryDeserialize |  | yes | **open** |
| AddEntryInAccelTable |  | yes | **open** |
| AddEntryInTable |  | yes | **open** |
| AddEntryInternal |  | yes | **open** |
| AddEntryMove |  | yes | **open** |
| AddEntryRename |  | yes | **open** |
| AddEntryStore |  | yes | **open** |
| AddFileDrawerInSequence |  | yes | **open** |
| AddFileInAccelTable |  | yes | **open** |
| AddGroupPropertyID |  | yes | **open** |
| AddMember |  | yes | **open** |
| AddName |  | yes | **open** |
| AddRandomDiscrAttribute |  | yes | **open** |
| AddVolumeInSequence |  | yes | **open** |
| alloc_context |  | yes | **open** |
| alloc_file_handle |  | yes | **open** |
| alloc_file_handle0 |  | yes | **open** |
| alloc_internal_file_handle |  | yes | **open** |
| Allocate |  | yes | **open** |
| Allocate_Sequence_of_Unspecified |  | yes | **open** |
| AllocateSTNode |  | yes | **open** |
| ASCIItoInteger |  | yes | **open** |
| AssemblePermissionString |  | yes | **open** |
| AssignNewPositionsForDir |  | yes | **open** |
| AssignNewPositionsForTable |  | yes | **open** |
| ATH_BUILD_KEY |  | yes | **open** |
| ATH_DECRYPT_CBCC |  | yes | **open** |
| ATH_ENCRYPT_CBCC |  | yes | **open** |
| ATH_ENCRYPT_ECB |  | yes | **open** |
| ATH_SET_ODD_PARITY |  | yes | **open** |
| atoib |  | yes | **open** |
| AttachContextArea |  | yes | **open** |
| AttrDirAccess |  | yes | **open** |
| AttrDirExists |  | yes | **open** |
| AttrDirName |  | yes | **open** |
| AttrFileAccess |  | yes | **open** |
| AttrFileName |  | yes | **open** |
| attribute_file_p |  | yes | n/a (SDS attribute files; Drongo keeps attributes in .xns-attributes, hidden as clutter) |
| attribute_here |  | yes | **open** |
| AttributeFileDate |  | yes | **open** |
| AttrInAccelFile |  | yes | **open** |
| AttrToAccessList |  | yes | **open** |
| AttrToAccessList4 |  | yes | **open** |
| AttrToAccessList5 |  | yes | **open** |
| AttrToBoolean |  | yes | **open** |
| AttrToCardinal |  | yes | **open** |
| AttrToCHNameString |  | yes | **open** |
| AttrToFileID |  | yes | **open** |
| AttrToLongCardinal |  | yes | **open** |
| AttrToOrdering |  | yes | **open** |
| AttrToPosition |  | yes | **open** |
| AttrToString |  | yes | **open** |
| AttrToUser |  | yes | **open** |
| AttrTypeInSequence |  | yes | **open** |
| Authentication2_ChangeSimpleKey |  | yes | **open** |
| Authentication2_ChangeStrongKey |  | yes | **open** |
| Authentication2_CheckSimpleCredentials |  | yes | **open** |
| Authentication2_CreateSimpleKey |  | yes | **open** |
| Authentication2_CreateStrongKey |  | yes | **open** |
| Authentication2_DeleteSimpleKey |  | yes | **open** |
| Authentication2_DeleteStrongKey |  | yes | **open** |
| Authentication2_GetStrongCredentials |  | yes | **open** |
| BackoutChanges |  | yes | **open** |
| bd_check |  | yes | **open** |
| bdt_error |  | yes | **open** |
| bdt_sink_servers |  | yes | **open** |
| bdt_source_group_propid |  | yes | **open** |
| bdt_termination_procedure |  | yes | **open** |
| BooleanToAttr |  | yes | **open** |
| BroadcastForServers |  | yes | **open** |
| BuildAccelTable |  | yes | **open** |
| BuildSTTree |  | yes | **open** |
| BusErrorSignalHandler |  | yes | **open** |
| Bytes_Copy |  | yes | **open** |
| Cache_Online_CHS_Addresses |  | yes | **open** |
| Cache_Sink_Doms |  | yes | **open** |
| Cache_Sink_Members |  | yes | **open** |
| Cache_Sink_Objects |  | yes | **open** |
| Cache_Sink_Orgs |  | yes | **open** |
| Caching_CHSMembers |  | yes | **open** |
| Caching_Domains |  | yes | **open** |
| Caching_Members |  | yes | **open** |
| Caching_Objects |  | yes | **open** |
| Caching_Organizations |  | yes | **open** |
| Caching_Servers |  | yes | **open** |
| Caching_Services |  | yes | **open** |
| cancel_continuance_timer |  | yes | **open** |
| CardinalToAttr |  | yes | **open** |
| ch_name_from_strings |  | yes | **open** |
| CH_NameToString |  | yes | **open** |
| CH_StringToName |  | yes | **open** |
| ChangeAdministratorPrivileges |  | yes | **open** |
| ChangeAttribute |  | yes | **open** |
| ChangeAttributesInAccelTable |  | yes | **open** |
| ChangeAttrInSequence |  | yes | **open** |
| ChangeEntry |  | yes | **open** |
| ChangeExtAttribute |  | yes | **open** |
| ChangeFileDrawer |  | yes | **open** |
| ChangeLock |  | yes | **open** |
| ChangeMultiAttributes |  | yes | **open** |
| ChangeMultiExtAttributes |  | yes | **open** |
| ChangeOrderingFieldInAccelTable |  | yes | **open** |
| ChangeValue |  | yes | **open** |
| ChangeVolumeName |  | yes | **open** |
| ChangeVolumeState |  | yes | **open** |
| CharTranslation_Iso_To_Xerox |  | yes | **open** |
| CharTranslation_Xerox_To_Iso |  | yes | **open** |
| check_child_process_global_data |  | yes | **open** |
| check_configuration_file |  | yes | **open** |
| check_configuration_file_time |  | yes | **open** |
| Check_deb_out |  | yes | **open** |
| check_not_failure |  | yes | **open** |
| check_session |  | yes | checked (token only, verifier not checked; 3000 s idle (set_continuance_timer)) |
| CheckAccelTableAttrs |  | yes | **open** |
| CheckAccessControl |  | yes | **open** |
| CheckAccessList |  | yes | **open** |
| CheckAccessListAliases |  | yes | **open** |
| CheckAccessListGroups |  | yes | **open** |
| CheckAccessListNames |  | yes | **open** |
| CheckAccessRights |  | yes | checked (names then groups) |
| CheckAccessRightsToSubtree |  | yes | checked (Copy, Serialize) |
| checkAllChildrenPids |  | yes | **open** |
| CheckAndDeleteAttrFiles |  | yes | **open** |
| CheckAttribute |  | yes | checked (no value: AttributeValueError [disallowed, type]) |
| CheckChildrenPids |  | yes | **open** |
| CheckEffectiveAccess |  | yes | checked (file list, else parent default, domain administrator all) |
| CheckEntryPosition |  | yes | **open** |
| CheckFIDtableEntry |  | yes | **open** |
| CheckFileSizeConsistency |  | yes | **open** |
| CheckForEmptyVolume |  | yes | **open** |
| CheckFsSharedMemID |  | yes | **open** |
| CheckGracePeriod |  | yes | **open** |
| CheckMainServersPids |  | yes | **open** |
| CheckMembershipCache |  | yes | **open** |
| CheckoutLicense |  | yes | **open** |
| CheckPids |  | yes | **open** |
| CheckPointAccelTable |  | yes | **open** |
| CheckPositionsInDir |  | yes | **open** |
| CheckScavenge |  | yes | **open** |
| CheckSimpleCredsWithAuthServer |  | yes | **open** |
| CheckUnixAccessRights |  | yes | **open** |
| CheckVolumeRegistration |  | yes | **open** |
| CheckWildcardValidity |  | yes | **open** |
| CheckXNSAccessRights |  | yes | checked (defaulting up to the drawer) |
| ChekAccelFileAttrSeq |  | yes | **open** |
| childProcessTermination |  | yes | **open** |
| CHServers_To_Address |  | yes | **open** |
| CleanChildPid |  | yes | **open** |
| CleanInternalHandles |  | yes | **open** |
| CleanMainServerPid |  | yes | **open** |
| CleanPid |  | yes | **open** |
| Clear_Bytes |  | yes | **open** |
| ClearAccelTable |  | yes | **open** |
| ClearChNameList |  | yes | **open** |
| ClearDirTable |  | yes | **open** |
| Clearinghouse3_AddGroupProperty |  | yes | **open** |
| Clearinghouse3_AddItemProperty |  | yes | **open** |
| Clearinghouse3_AddMember |  | yes | **open** |
| Clearinghouse3_AddSelf |  | yes | **open** |
| Clearinghouse3_ChangeItem |  | yes | **open** |
| Clearinghouse3_CreateAlias |  | yes | **open** |
| Clearinghouse3_CreateObject |  | yes | **open** |
| Clearinghouse3_DeleteAlias |  | yes | **open** |
| Clearinghouse3_DeleteMember |  | yes | **open** |
| Clearinghouse3_DeleteObject |  | yes | **open** |
| Clearinghouse3_DeleteProperty |  | yes | **open** |
| Clearinghouse3_DeleteSelf |  | yes | **open** |
| Clearinghouse3_IsMember |  | yes | **open** |
| Clearinghouse3_ListAliases |  | yes | **open** |
| Clearinghouse3_ListAliasesOf |  | yes | **open** |
| Clearinghouse3_ListDomains |  | yes | **open** |
| Clearinghouse3_ListDomainsServed |  | yes | **open** |
| Clearinghouse3_ListObjects |  | yes | **open** |
| Clearinghouse3_ListOrganizations |  | yes | **open** |
| Clearinghouse3_ListProperties |  | yes | **open** |
| Clearinghouse3_LookupObject |  | yes | **open** |
| Clearinghouse3_RetrieveAddresses |  | yes | **open** |
| Clearinghouse3_RetrieveItem |  | yes | **open** |
| Clearinghouse3_RetrieveMembers |  | yes | **open** |
| ClearinghouseNameDefault |  | yes | **open** |
| CloseAccelTable |  | yes | **open** |
| CloseFIDtable |  | yes | **open** |
| CloseFileHandle |  | yes | **open** |
| CloseFilingSession |  | yes | **open** |
| cmpFID |  | yes | **open** |
| CmpNsAddr |  | yes | **open** |
| CmpnUnspecified |  | yes | **open** |
| CompactFidTable |  | yes | **open** |
| CompactVolFidTable |  | yes | **open** |
| Compare_Lower_String |  | yes | **open** |
| Compare_NSAddresses |  | yes | **open** |
| Compare_Server_With_Service |  | yes | **open** |
| Compare_Upper_String |  | yes | **open** |
| CompareMemberShip |  | yes | **open** |
| ComparePosition |  | yes | **open** |
| ComparePositionAttributes |  | yes | **open** |
| CompleteAccelTable |  | yes | **open** |
| CompNameInAttrSequences |  | yes | **open** |
| CompStringAttributesCaseI |  | yes | **open** |
| compute_checksum |  | yes | **open** |
| ComputeGMTOffset |  | yes | **open** |
| ComputePosition |  | yes | **open** |
| ConnectToNextCHS |  | yes | **open** |
| ConnectToNextCHServers |  | yes | **open** |
| console_message |  | yes | **open** |
| continuance_expiration |  | yes | **open** |
| ConvAccessListToExt |  | yes | **open** |
| ConvAccessListToInt |  | yes | **open** |
| convert_access_entry_4to5 |  | yes | checked (Filing 4 access set word) |
| convert_access_entry_5to4 |  | yes | checked (Filing 4 access set word) |
| Convert_ASCII_TO_XCC |  | yes | **open** |
| convert_attribute_access_4to5 |  | yes | **open** |
| convert_attribute_access_5to4 |  | yes | **open** |
| convert_attribute_size_4to5 |  | yes | checked (pages) |
| convert_attribute_size_5to4 |  | yes | checked (pages, rounded up) |
| convert_attributes_4to5 |  | yes | **open** |
| convert_attributes_5to4 |  | yes | **open** |
| Convert_String_Pas_To_Blocks |  | yes | **open** |
| ConvertTime |  | yes | **open** |
| copy_string |  | yes | **open** |
| CopyAttribute |  | yes | **open** |
| CopyKnownAccessTypes |  | yes | **open** |
| CountEntries |  | yes | **open** |
| cour_addr_req |  | yes | **open** |
| cour_bdt_finish |  | yes | **open** |
| cour_bdt_fork |  | yes | **open** |
| cour_begin_passthru |  | yes | **open** |
| cour_begin_passthru_when_idle |  | yes | **open** |
| cour_client_request |  | yes | **open** |
| cour_close_conn |  | yes | **open** |
| cour_close_other_conns |  | yes | **open** |
| cour_del_value |  | yes | **open** |
| cour_end_passthru |  | yes | **open** |
| cour_enter_service |  | yes | **open** |
| cour_establish_conn |  | yes | **open** |
| cour_establish_service |  | yes | **open** |
| cour_get_ret |  | yes | **open** |
| cour_get_value |  | yes | **open** |
| cour_handoff_fork |  | yes | **open** |
| cour_open_fd |  | yes | **open** |
| cour_poll_service |  | yes | **open** |
| cour_quit_service |  | yes | **open** |
| cour_raise |  | yes | **open** |
| cour_raise_system_error |  | yes | **open** |
| cour_register_helper |  | yes | **open** |
| cour_rem_addr_req |  | yes | **open** |
| cour_reset_uid |  | yes | **open** |
| Cour_Retrieve_Item |  | yes | **open** |
| cour_retrieve_item |  | yes | **open** |
| cour_send_call |  | yes | **open** |
| cour_send_call_get_ret |  | yes | **open** |
| cour_send_noproc_return |  | yes | **open** |
| cour_send_return |  | yes | **open** |
| cour_server_countdown |  | yes | **open** |
| cour_set_value |  | yes | **open** |
| cour_special_handoff_fork |  | yes | **open** |
| cour_timer |  | yes | **open** |
| CpynUnspecified |  | yes | **open** |
| CpySessionStruct |  | yes | **open** |
| CrashSignalHandler |  | yes | **open** |
| Create_Strong_Key_From_Pas |  | yes | **open** |
| Create_Strong_Service_Pas |  | yes | **open** |
| CreateClientStrongKey |  | yes | **open** |
| CreateDesktopsDirAttributes |  | yes | **open** |
| CreateEmptyAttrFile |  | yes | **open** |
| CreateEmptyOplog |  | yes | **open** |
| CreateFidTable |  | yes | **open** |
| CreateFileDrawer |  | yes | **open** |
| CreateUserGroup |  | yes | **open** |
| CreateVolume |  | yes | **open** |
| CreateVolumeAttributes |  | yes | **open** |
| ctrlcHandler |  | yes | **open** |
| Deallocate |  | yes | **open** |
| DebugAttributeSequence |  | yes | **open** |
| decrement_bdt_count |  | yes | **open** |
| DegradeLock |  | yes | **open** |
| DelChar |  | yes | **open** |
| DeleteAttrFiles |  | yes | **open** |
| DeleteDesktop |  | yes | **open** |
| DeleteEntry |  | yes | **open** |
| DeleteEntryInAccelTable |  | yes | **open** |
| DeleteEntryInternal |  | yes | **open** |
| DeleteExtraAttrFiles |  | yes | **open** |
| DeleteFidTable |  | yes | **open** |
| DeleteFile |  | yes | **open** |
| DeleteFileDrawer |  | yes | **open** |
| DeleteFileID |  | yes | **open** |
| DeleteFileIDFromPath |  | yes | **open** |
| DeleteFileInAccFile |  | yes | **open** |
| DeleteFileTree |  | yes | **open** |
| DeleteMember |  | yes | **open** |
| DeleteObject |  | yes | **open** |
| DeleteOpLog |  | yes | **open** |
| DeletePartiallyCreatedFiles |  | yes | **open** |
| DeleteSingleEntry |  | yes | **open** |
| DeleteSubTree |  | yes | **open** |
| DeleteTree |  | yes | **open** |
| DeleteVolume |  | yes | **open** |
| DestroyContextArea |  | yes | **open** |
| DetachChildServer |  | yes | **open** |
| DisplayAccessEntry |  | yes | **open** |
| DisplayAccessList |  | yes | **open** |
| DisplayAccessType |  | yes | **open** |
| DisplayActivity |  | yes | **open** |
| DisplayAttribute |  | yes | **open** |
| DisplayAttributeFile |  | yes | **open** |
| DisplayAttributeInFile |  | yes | **open** |
| DisplayAttributeSequence |  | yes | **open** |
| displayChoices |  | yes | **open** |
| DisplayDesktopInfo |  | yes | **open** |
| DisplayVolumeInfo |  | yes | **open** |
| DomainNameFromString |  | yes | **open** |
| DuplicateAttribute |  | yes | **open** |
| DuplicateAttrSequence |  | yes | **open** |
| DuplicatePosition |  | yes | **open** |
| EmptyOperationLog |  | yes | **open** |
| EmStopServiceCmd |  | yes | **open** |
| EndRPCCheckPointAccelTable |  | yes | **open** |
| equal_verifier |  | yes | **open** |
| ErrorInd |  | yes | **open** |
| examDefault |  | yes | **open** |
| excmd_service |  | yes | **open** |
| ExistInAccelTable |  | yes | **open** |
| Expand_DomainName |  | yes | **open** |
| Expand_Name |  | yes | **open** |
| ExpandDefaultedAccessListAttr |  | yes | checked (defaulted lists shown expanded) |
| ExpandUnixPath |  | yes | **open** |
| ExtractAttributeFromSequence |  | yes | **open** |
| ExtractNames |  | yes | **open** |
| FetchExtAttribute |  | yes | **open** |
| FileDate |  | yes | **open** |
| FileDirName |  | yes | **open** |
| FileExists |  | yes | **open** |
| fileExists |  | yes | **open** |
| FileIDToAttr |  | yes | **open** |
| FileInUse |  | yes | **open** |
| FileNameFromPathname |  | yes | **open** |
| FileNotFound |  | yes | **open** |
| Filing5_ChangeAttributes |  | yes | **open** |
| Filing5_ChangeControls |  | yes | **open** |
| Filing5_Close |  | yes | **open** |
| Filing5_Continue |  | yes | **open** |
| Filing5_Copy |  | yes | **open** |
| Filing5_Create |  | yes | **open** |
| Filing5_Delete |  | yes | **open** |
| Filing5_Deserialize |  | yes | **open** |
| Filing5_Find |  | yes | **open** |
| Filing5_GetAttributes |  | yes | **open** |
| Filing5_GetControls |  | yes | **open** |
| Filing5_List |  | yes | **open** |
| Filing5_Logoff |  | yes | **open** |
| Filing5_Logon |  | yes | **open** |
| Filing5_Move |  | yes | **open** |
| Filing5_Open |  | yes | **open** |
| Filing5_Replace |  | yes | **open** |
| Filing5_ReplaceBytes |  | yes | **open** |
| Filing5_Retrieve |  | yes | **open** |
| Filing5_RetrieveBytes |  | yes | **open** |
| Filing5_Serialize |  | yes | **open** |
| Filing5_Store |  | yes | **open** |
| Filing5_UnifyAccessLists |  | yes | **open** |
| FillupStrWithChsName |  | yes | **open** |
| FilterAttrSequence |  | yes | **open** |
| find_address |  | yes | **open** |
| Find_CHS_CB_From_NSAddress |  | yes | **open** |
| Find_CHServer_CB_From_Name |  | yes | **open** |
| Find_Domain_CB |  | yes | **open** |
| Find_Organization_CB |  | yes | **open** |
| Find_Server_CB_From_Name |  | yes | **open** |
| Find_Server_CB_From_NSAddress |  | yes | **open** |
| Find_Service_CB_From_Name |  | yes | **open** |
| Find_Service_CB_From_NSAddress |  | yes | **open** |
| FindAccelTable |  | yes | **open** |
| FindAccess |  | yes | **open** |
| FindAccessListName |  | yes | **open** |
| FindEntryInAccelTable |  | yes | **open** |
| FindName |  | yes | **open** |
| FlushAndClose |  | yes | **open** |
| Free_CHServer_CB |  | yes | **open** |
| free_context |  | yes | read (frees the context's file locks (free_file_locks)) |
| Free_Domain_CB |  | yes | **open** |
| free_file_locks |  | yes | **open** |
| Free_Organization_CB |  | yes | **open** |
| Free_Server_CB |  | yes | **open** |
| Free_Service_CB |  | yes | **open** |
| FreeDesktopInfoSequence |  | yes | **open** |
| FreeExtAttributes |  | yes | **open** |
| FreeFileDrawerInfoSequence |  | yes | **open** |
| FreeIntAccessList |  | yes | **open** |
| freeSessionInfoSequence |  | yes | **open** |
| FreeVolumeInfoSequence |  | yes | **open** |
| from_external_handle |  | yes | **open** |
| fs_alloc_stats |  | yes | **open** |
| FS_internalize_SegmentOfAttributeSequence |  | yes | **open** |
| FS_internalize_StreamOfAttributeSequence |  | yes | **open** |
| fs_stat |  | yes | **open** |
| FSAddFileDrawer |  | yes | **open** |
| FsAdminSessionttyName |  | yes | **open** |
| FSChangeFileDrawer |  | yes | **open** |
| FSChangeProfile |  | yes | **open** |
| FSChangeVolume |  | yes | **open** |
| FSCreateVolume |  | yes | **open** |
| FSDeleteDesktop |  | yes | **open** |
| FSDeleteFileDrawer |  | yes | **open** |
| FSDeleteVolume |  | yes | **open** |
| FSListDesktops |  | yes | **open** |
| FSListFileDrawers |  | yes | **open** |
| FSListVolumes |  | yes | **open** |
| FSOfflineVolume |  | yes | **open** |
| FSOnlineVolume |  | yes | **open** |
| FSResetScavengerLog |  | yes | **open** |
| FSScavengeVolume |  | yes | **open** |
| FSShowActivity |  | yes | **open** |
| FSShowProfile |  | yes | **open** |
| FSShowScavengerLog |  | yes | **open** |
| FSStopService |  | yes | **open** |
| garbage_collect_contexts |  | yes | **open** |
| GarbageCollectEntry |  | yes | **open** |
| get_auth_err_msg |  | yes | **open** |
| get_auth_pblm_msg |  | yes | **open** |
| Get_CHS_Members |  | yes | **open** |
| get_data_filename |  | yes | checked (directory content in .XNSDirContent (Drongo .xns-content)) |
| get_directory_name |  | yes | **open** |
| get_home_address |  | yes | **open** |
| get_is_directory |  | yes | **open** |
| get_max_filename_length |  | yes | **open** |
| get_name |  | yes | **open** |
| get_o_veri |  | yes | **open** |
| get_service_root |  | yes | **open** |
| get_tty |  | yes | **open** |
| get_unix_pathname |  | yes | **open** |
| get_version |  | yes | **open** |
| Get_XNS_User |  | yes | **open** |
| GetAccelTable |  | yes | **open** |
| GetAccessType |  | yes | **open** |
| GetAllAttributes |  | yes | **open** |
| GetAllExtAttributes |  | yes | **open** |
| GetAllUnixFileAttributes |  | yes | **open** |
| GetAttrFileSize |  | yes | **open** |
| GetAttribute |  | yes | **open** |
| GetAttributeSequences |  | yes | **open** |
| GetAttributesInAccelTable |  | yes | **open** |
| GetAttrInSequence |  | yes | **open** |
| GetAttrInSequence0 |  | yes | **open** |
| GetAttrInSequence1 |  | yes | **open** |
| GetCachedFilingSession |  | yes | **open** |
| GetCalsType |  | yes | **open** |
| GetChildrenCount |  | yes | **open** |
| GetChoice |  | yes | **open** |
| GetCHSAddress |  | yes | **open** |
| GetContextAccessRights |  | yes | **open** |
| getCurrentLoggedInUserName |  | yes | **open** |
| getCurrentLoggedInUserPasswd |  | yes | **open** |
| GetCurrentUser |  | yes | **open** |
| GetDataFile |  | yes | checked (directory content file) |
| GetDecimal |  | yes | **open** |
| GetDirectoryTable |  | yes | **open** |
| GetDistNameStr |  | yes | **open** |
| GetDistNameStr_SmsStub |  | yes | **open** |
| GetDrawerName |  | yes | **open** |
| GetDummyVolInfo |  | yes | **open** |
| GetEmptyAttributeSequence |  | yes | **open** |
| GetEntryPosition |  | yes | **open** |
| GetExplicitAccessList |  | yes | **open** |
| GetExtAttribute |  | yes | **open** |
| GetFIDkeyFromUnixPath |  | yes | **open** |
| GetFileIDFromUnixPath |  | yes | **open** |
| GetFileIDFromUnixPathInternal |  | yes | **open** |
| GetFileRandomDiscr |  | yes | **open** |
| GetFirstPosition |  | yes | **open** |
| GetFsSharedMemID |  | yes | **open** |
| GetGlobalChildrenCount |  | yes | **open** |
| GetHashKey |  | yes | **open** |
| GetHomeAddress |  | yes | **open** |
| GetID |  | yes | **open** |
| GetLastModifiedTime |  | yes | **open** |
| GetLastPosition |  | yes | **open** |
| getLength |  | yes | **open** |
| GetLimitFromNode |  | yes | **open** |
| GetMainServersCount |  | yes | **open** |
| GetMidPosition |  | yes | **open** |
| GetMultiAttributes |  | yes | **open** |
| GetMultiExtAttributes |  | yes | **open** |
| GetMultiUnixFileAttributes |  | yes | **open** |
| GetNameVersion |  | yes | **open** |
| GetNbOfSharedLocks |  | yes | **open** |
| GetNbOfSubFilesUsed |  | yes | **open** |
| GetNbOfUses |  | yes | **open** |
| GetNetworkAddress |  | yes | **open** |
| GetNewVolumeName |  | yes | **open** |
| GetNumberOfChildren |  | yes | **open** |
| GetNumberOfVolumeSessions |  | yes | **open** |
| GetOperationLogSize |  | yes | **open** |
| GetOrderingAttr |  | yes | **open** |
| GetOrderingType |  | yes | **open** |
| GetParent |  | yes | **open** |
| GetParentName |  | yes | **open** |
| GetPathFromNode |  | yes | **open** |
| GetPidsCount |  | yes | **open** |
| GetPositionInAccelTable |  | yes | **open** |
| GetScavengeStatus |  | yes | **open** |
| GetSizeFromNode |  | yes | **open** |
| GetSizeLimit |  | yes | **open** |
| GetStoredSize |  | yes | **open** |
| GetSubtreeSizeFromAttr |  | yes | **open** |
| GetSubtreeSizeFromFile |  | yes | **open** |
| GetText |  | yes | **open** |
| GetTmpDbmPath |  | yes | **open** |
| GetUnixErrMsg |  | yes | **open** |
| GetUnixFile_type |  | yes | **open** |
| GetUnixFileAttribute |  | yes | **open** |
| GetUnixPathFromFileID |  | yes | **open** |
| GetValidChsName |  | yes | **open** |
| GetVolumeAttributes |  | yes | **open** |
| GetVolumeName |  | yes | **open** |
| GetVolumePath |  | yes | **open** |
| getXNSuser |  | yes | **open** |
| GetYesNo |  | yes | **open** |
| grab_context |  | yes | **open** |
| Hash_Pas |  | yes | **open** |
| hashpass |  | yes | **open** |
| hex_val |  | yes | **open** |
| iGetNbOfSharedLocks |  | yes | **open** |
| iGetNbOfSubFilesUsed |  | yes | **open** |
| iGetNbOfUses |  | yes | **open** |
| iIsExclusivelyLocked |  | yes | **open** |
| increment_bdt_count_and_fork |  | yes | **open** |
| Init_CHServers |  | yes | **open** |
| init_context |  | yes | **open** |
| init_context_area |  | yes | **open** |
| Init_Domains |  | yes | **open** |
| init_file_handle |  | yes | **open** |
| init_multi_calls |  | yes | **open** |
| Init_Organizations |  | yes | **open** |
| Init_Servers |  | yes | **open** |
| Init_Services |  | yes | **open** |
| InitAccelTable |  | yes | **open** |
| InitAccess |  | yes | **open** |
| InitContextLockFlags |  | yes | **open** |
| InitializeProfileData |  | yes | **open** |
| InitializeScavLog |  | yes | **open** |
| InitilizeOpLog |  | yes | **open** |
| InitPidsArray |  | yes | **open** |
| InsertEntryAfter |  | yes | **open** |
| InsertEntryBefore |  | yes | **open** |
| InsertEntryByDate |  | yes | **open** |
| InsertEntryByName |  | yes | **open** |
| InsertEntryByPosition |  | yes | **open** |
| InsertEntryInTable |  | yes | **open** |
| InterpretAnyError |  | yes | **open** |
| InterpretAuthenticationError |  | yes | **open** |
| InterpretClearinghouseError |  | yes | **open** |
| interprete_authentication_error |  | yes | **open** |
| interprete_authentication_problem |  | yes | **open** |
| InterpretFilingError |  | yes | **open** |
| invisible_file_p |  | yes | checked (.XNSDirContent and attribute files are no children (tree::is_clutter)) |
| iRenameHandles |  | yes | **open** |
| is3PartName |  | yes | **open** |
| is_current_context_locked |  | yes | **open** |
| is_failure |  | yes | **open** |
| Is_Member |  | yes | **open** |
| is_not_failure |  | yes | **open** |
| is_not_success |  | yes | **open** |
| is_service_root |  | yes | **open** |
| is_success |  | yes | **open** |
| is_symbolic_link |  | yes | **open** |
| is_type |  | yes | **open** |
| is_unix_directory |  | yes | **open** |
| IsAccessTypeKnown |  | yes | **open** |
| IsAsciiStr |  | yes | **open** |
| IsCurrentLoggedInUser |  | yes | **open** |
| isDefFields |  | yes | **open** |
| IsDeviceFull |  | yes | **open** |
| IsDirectory |  | yes | **open** |
| isEmpty |  | yes | **open** |
| IsExclusivelyLocked |  | yes | **open** |
| IsExplicitName |  | yes | **open** |
| isExtAttr |  | yes | **open** |
| IsFidTableConsistent |  | yes | **open** |
| IsFsSharedMemIDValid |  | yes | **open** |
| isFullQual |  | yes | **open** |
| IsIllegalChar |  | yes | **open** |
| IsMember |  | yes | **open** |
| IsMember_NoAlias |  | yes | **open** |
| IsMemberOfGroup |  | yes | **open** |
| IsMembershipCacheEntry |  | yes | **open** |
| isNSNdefault |  | yes | **open** |
| IsNullCompInChName |  | yes | **open** |
| IsNullCompInChNameStr |  | yes | **open** |
| IsSymbolicLink |  | yes | **open** |
| isValidChar |  | yes | **open** |
| IsXnsAsciiFile |  | yes | checked (type text: LF to CR on the way out) |
| isYNdefault |  | yes | **open** |
| ItemToString |  | yes | **open** |
| itoa |  | yes | **open** |
| KillAllChildrenProcesses |  | yes | **open** |
| l_allfeat |  | yes | **open** |
| l_any_set |  | yes | **open** |
| l_asc_date |  | yes | **open** |
| l_basic_conn |  | yes | **open** |
| l_bin_date |  | yes | **open** |
| l_br |  | yes | **open** |
| l_check |  | yes | **open** |
| l_checkoff |  | yes | **open** |
| l_cksum_ok |  | yes | **open** |
| l_clr_rcv_queue |  | yes | **open** |
| l_conn_msg |  | yes | **open** |
| l_connect |  | yes | **open** |
| l_connect_port |  | yes | **open** |
| l_crypt |  | yes | **open** |
| l_date |  | yes | **open** |
| l_extract_date |  | yes | **open** |
| l_featon |  | yes | **open** |
| l_get_cksum |  | yes | **open** |
| l_get_date |  | yes | **open** |
| l_get_id |  | yes | **open** |
| l_get_lfile |  | yes | **open** |
| l_get_port |  | yes | **open** |
| l_getattr |  | yes | **open** |
| l_getattr_init |  | yes | **open** |
| l_getexp |  | yes | **open** |
| l_handshake |  | yes | **open** |
| l_hbs |  | yes | **open** |
| l_host |  | yes | **open** |
| l_init_file |  | yes | **open** |
| l_int_month |  | yes | **open** |
| l_key |  | yes | **open** |
| l_lfclose |  | yes | **open** |
| l_lfgets |  | yes | **open** |
| l_lfseek |  | yes | **open** |
| l_master_list_lfp |  | yes | **open** |
| l_modify |  | yes | **open** |
| l_movelong |  | yes | **open** |
| l_msg_cksum |  | yes | **open** |
| l_msgrdy |  | yes | **open** |
| l_open_file |  | yes | **open** |
| l_parse_feature_line |  | yes | **open** |
| l_parse_server_line |  | yes | **open** |
| l_rcvheart |  | yes | **open** |
| l_rcvmsg |  | yes | **open** |
| l_rcvmsg_type |  | yes | **open** |
| l_read_lfile |  | yes | **open** |
| l_select_one |  | yes | **open** |
| l_sndmsg |  | yes | **open** |
| l_start_ok |  | yes | **open** |
| l_str_crypt |  | yes | **open** |
| l_str_dcrypt |  | yes | **open** |
| l_string_key |  | yes | **open** |
| l_upgrade_feat |  | yes | **open** |
| l_zinit |  | yes | **open** |
| lis_getunitid |  | yes | **open** |
| ListDesktops |  | yes | **open** |
| ListFileDrawers |  | yes | **open** |
| ListVolumes |  | yes | **open** |
| lm_auth_data |  | yes | **open** |
| lm_check |  | yes | **open** |
| lm_checkout |  | yes | **open** |
| lm_disconn |  | yes | **open** |
| lm_display |  | yes | **open** |
| lm_errstring |  | yes | **open** |
| lm_flush_config |  | yes | **open** |
| lm_get_config |  | yes | **open** |
| lm_getid_type |  | yes | **open** |
| lm_hostname |  | yes | **open** |
| lm_idle |  | yes | **open** |
| lm_init |  | yes | **open** |
| lm_lic_where |  | yes | **open** |
| lm_master_list |  | yes | **open** |
| lm_next_conf |  | yes | **open** |
| lm_perror |  | yes | **open** |
| lm_set_attr |  | yes | **open** |
| lm_setup |  | yes | **open** |
| lm_status |  | yes | **open** |
| lm_test_conf |  | yes | **open** |
| lm_timer |  | yes | **open** |
| lm_username |  | yes | **open** |
| load_configuration_file |  | yes | **open** |
| local_address |  | yes | **open** |
| local_address_with_net |  | yes | **open** |
| lock_allocation_table |  | yes | **open** |
| lock_context |  | yes | **open** |
| lock_context_and_allocation |  | yes | **open** |
| lock_file_locks |  | yes | **open** |
| LockFile |  | yes | **open** |
| LockXNSVolumeLocation |  | yes | **open** |
| LongCardinalToAttr |  | yes | **open** |
| Lookup_CHServers_Address |  | yes | **open** |
| Lookup_WellKnown_CHServers |  | yes | **open** |
| LookupDistinguishedName |  | yes | **open** |
| LookupObject |  | yes | **open** |
| LookupObjectAndCHAddress |  | yes | **open** |
| LookupServiceRoot |  | yes | **open** |
| lowercase |  | yes | **open** |
| lowercasen |  | yes | **open** |
| lu_getdtablesize |  | yes | **open** |
| lu_gethostid |  | yes | **open** |
| main |  | yes | **open** |
| make01YN |  | yes | **open** |
| MakeAttributesWithTypes |  | yes | **open** |
| MakeAuth1SimCredsVer |  | yes | **open** |
| MakeChoiceList |  | yes | **open** |
| MakeDataFileName |  | yes | **open** |
| MakeDirectoryName |  | yes | **open** |
| MakeEntryFromAttributes |  | yes | **open** |
| MakeEntryFromFile |  | yes | **open** |
| MakeFileName |  | yes | **open** |
| MakeLocalAddressString |  | yes | **open** |
| MakeOplogPath |  | yes | **open** |
| MakeScavLogPath |  | yes | **open** |
| MakeSimCredsAndVer |  | yes | **open** |
| MakeSimCredsVer |  | yes | **open** |
| MakeSimpleCredsAndVerifier |  | yes | **open** |
| MakeSpaceString |  | yes | **open** |
| MakeUnixName |  | yes | **open** |
| MakeVersion |  | yes | **open** |
| makeYN01 |  | yes | **open** |
| MaskPosition |  | yes | **open** |
| MemberFromString |  | yes | **open** |
| MembershipCacheMaint |  | yes | **open** |
| MergeAttributeSequences |  | yes | **open** |
| MergeAttrSeqsAndClear |  | yes | **open** |
| MesDecRan |  | yes | **open** |
| MesEntCom |  | yes | **open** |
| MesInvCho |  | yes | **open** |
| MesMaxLen |  | yes | **open** |
| MesMinLen |  | yes | **open** |
| MesMore |  | yes | **open** |
| MesMustSp |  | yes | **open** |
| MesOutRan |  | yes | **open** |
| MesParReq |  | yes | **open** |
| MesSiChar |  | yes | **open** |
| MesStrLong |  | yes | **open** |
| MidPosWithEnd |  | yes | **open** |
| MidPosWithStart |  | yes | **open** |
| mkStr |  | yes | **open** |
| MoreText |  | yes | **open** |
| MoveFile |  | yes | **open** |
| NameFromString |  | yes | **open** |
| NetAccessError |  | yes | **open** |
| new_local_address |  | yes | **open** |
| NewPositionForEntry |  | yes | **open** |
| NewVolumePath |  | yes | **open** |
| NoAccess |  | yes | **open** |
| nop |  | yes | **open** |
| NoSuchObject |  | yes | **open** |
| NoSuchProperty |  | yes | **open** |
| NullAttribute |  | yes | **open** |
| OffLineVolume |  | yes | **open** |
| OnlineVolume |  | yes | **open** |
| OpenByFID |  | yes | **open** |
| OpenCourierStream |  | yes | **open** |
| OpenDbm |  | yes | **open** |
| OpenDesktopDir |  | yes | **open** |
| OpenFIDtable |  | yes | **open** |
| OpenFilingSession |  | yes | **open** |
| openmsgfile |  | yes | **open** |
| OpenRoot |  | yes | **open** |
| OrderingToAttr |  | yes | **open** |
| our_bdt_read_abort |  | yes | **open** |
| our_bdt_read_end |  | yes | **open** |
| our_bdt_read_fill_buffer |  | yes | **open** |
| our_bdt_read_init |  | yes | **open** |
| our_bdt_write_abort |  | yes | **open** |
| our_bdt_write_end |  | yes | **open** |
| our_bdt_write_flush_buffer |  | yes | **open** |
| our_bdt_write_init |  | yes | **open** |
| our_cour_bdt_read |  | yes | **open** |
| our_cour_bdt_write |  | yes | **open** |
| ParentPathName |  | yes | **open** |
| password_prompt |  | yes | **open** |
| PositionToAttr |  | yes | **open** |
| PositionUnavailableError |  | yes | **open** |
| PostTime |  | yes | **open** |
| PreAllocateAccelFileSeq |  | yes | **open** |
| PrefixSpecialChars |  | yes | **open** |
| PreForkCheckPointAccelTable |  | yes | **open** |
| Print_Bytes |  | yes | **open** |
| Print_Bytes_Bit |  | yes | **open** |
| Print_Bytes_Decimal |  | yes | **open** |
| Print_Bytes_Octal |  | yes | **open** |
| PrintAccelTable |  | yes | **open** |
| printbytes |  | yes | **open** |
| PrintDesktopInfoSequence |  | yes | **open** |
| PrintDirTable |  | yes | **open** |
| PrintEntry |  | yes | **open** |
| PrintFileDrawerInfoSequence |  | yes | **open** |
| PrintIntAccessList |  | yes | **open** |
| PrintPercentDone |  | yes | **open** |
| PrintProperties |  | yes | **open** |
| PrintSessionInfoSequence |  | yes | **open** |
| printSessionInfoStruct |  | yes | **open** |
| PrintStringName |  | yes | **open** |
| PrintVolumeInfoSequence |  | yes | **open** |
| Process_Aut2_ErrorCodes |  | yes | **open** |
| Process_Clr3_ErrorCodes |  | yes | **open** |
| ProcessDirChildren |  | yes | **open** |
| PromoteLock |  | yes | **open** |
| PropagateSubtreeChanges |  | yes | **open** |
| PseudoMain |  | yes | **open** |
| PurgeAccelTable |  | yes | **open** |
| RaiseFsAdminError |  | yes | **open** |
| RaiseScsxErrors |  | yes | **open** |
| ReadAccelFile |  | yes | **open** |
| ReadAttributeFile |  | yes | **open** |
| ReadAttributeFilei |  | yes | **open** |
| ReadAttrPrtDebugInfo |  | yes | **open** |
| ReadEntry |  | yes | **open** |
| ReadProfile |  | yes | **open** |
| real_text_file_p |  | yes | **open** |
| RebuildFID |  | yes | **open** |
| RebuildFidTable |  | yes | **open** |
| RebuildPath |  | yes | **open** |
| RebuildSubTreeSize |  | yes | **open** |
| RebuildVolumeFidTable |  | yes | **open** |
| RecordChildPid |  | yes | **open** |
| RecordMainServerPid |  | yes | **open** |
| RecordPid |  | yes | **open** |
| RecursiveFidUpdate |  | yes | **open** |
| RegisterVolume |  | yes | **open** |
| RegStopServiceCmd |  | yes | **open** |
| RejectErrorToString |  | yes | **open** |
| release |  | yes | **open** |
| release_context_locks |  | yes | **open** |
| ReleaseAllContextsLocks |  | yes | **open** |
| ReleaseExclusiveImplicitLock |  | yes | **open** |
| ReleaseExclusiveLock |  | yes | **open** |
| ReleaseSharedImplicitLock |  | yes | **open** |
| ReleaseSharedLock |  | yes | **open** |
| remote_address |  | yes | **open** |
| RemoveAttributeFromSequence |  | yes | **open** |
| removeBlanks |  | yes | **open** |
| RemoveEntry |  | yes | **open** |
| RemoveNullAttributesFromSequence |  | yes | **open** |
| RenameDaemons |  | yes | **open** |
| RenameFidTable |  | yes | **open** |
| RenameHandles |  | yes | **open** |
| RenameOpLog |  | yes | **open** |
| ReportSessionInfos |  | yes | **open** |
| reset_continuance_timer |  | yes | **open** |
| ResetFIDInconsistent |  | yes | **open** |
| ResetLogAndFree |  | yes | **open** |
| ResolveEntry |  | yes | **open** |
| restore_context |  | yes | **open** |
| restore_current_context |  | yes | **open** |
| Retrieve_Chs_Data |  | yes | **open** |
| ReturnAccessError |  | yes | **open** |
| ReturnArgumentError |  | yes | **open** |
| ReturnAttributeTypeError |  | yes | **open** |
| ReturnAttributeValueError |  | yes | **open** |
| ReturnAuthenticationError |  | yes | **open** |
| ReturnConnectionError |  | yes | **open** |
| ReturnControlTypeError |  | yes | **open** |
| ReturnControlValueError |  | yes | **open** |
| ReturnHandleError |  | yes | **open** |
| ReturnInsertionError |  | yes | **open** |
| ReturnNoSuchProcedureValueError |  | yes | **open** |
| ReturnRangeError |  | yes | **open** |
| ReturnScopeTypeError |  | yes | **open** |
| ReturnScopeValueError |  | yes | **open** |
| ReturnServiceError |  | yes | **open** |
| ReturnSessionError |  | yes | **open** |
| ReturnSpaceError |  | yes | **open** |
| ReturnTransferError |  | yes | **open** |
| ReturnUndefinedError |  | yes | **open** |
| reverse |  | yes | **open** |
| RPC_End_CleanUp |  | yes | **open** |
| RPC_Start |  | yes | **open** |
| rpc_Timeout |  | yes | **open** |
| SaveAccelTable |  | yes | **open** |
| SaveExtAttributes |  | yes | **open** |
| SaveFsSharedMemID |  | yes | **open** |
| ScavCheckAttribute |  | yes | **open** |
| Scavenge |  | yes | **open** |
| Search_For_Member |  | yes | **open** |
| SegViolationSignalHandler |  | yes | **open** |
| SelfRegister |  | yes | **open** |
| SelfRegister0 |  | yes | **open** |
| SendContinue |  | yes | **open** |
| ServerExit |  | yes | **open** |
| ServerStart |  | yes | **open** |
| Set_CHS_Address |  | yes | **open** |
| set_continuance_timer |  | yes | **open** |
| set_filedate_from_xns |  | yes | **open** |
| set_home_address |  | yes | **open** |
| Set_String_To_Lowercase |  | yes | **open** |
| SetAccess |  | yes | **open** |
| SetAccessType |  | yes | **open** |
| SetCachedFilingSession |  | yes | **open** |
| SetExclusiveImplicitLock |  | yes | **open** |
| SetExclusiveLock |  | yes | **open** |
| SetFIDInconsistent |  | yes | **open** |
| SetFileModeBit |  | yes | **open** |
| SetGroupExecBit |  | yes | **open** |
| SetNodeLimit |  | yes | **open** |
| SetNodePath |  | yes | **open** |
| SetNodeSize |  | yes | **open** |
| SetScavengerVolume |  | yes | **open** |
| SetSharedImplicitLock |  | yes | **open** |
| SetSharedLock |  | yes | **open** |
| SetSizeLimit |  | yes | **open** |
| SetWorldExecBit |  | yes | **open** |
| SetXNSDefaultsFromEnv |  | yes | **open** |
| ShiftAttrSeq |  | yes | **open** |
| ShowActivityCmd |  | yes | **open** |
| ShowHostAddress |  | yes | **open** |
| ShowScavengerLog |  | yes | **open** |
| ShowService |  | yes | **open** |
| SigChildSignalHandler |  | yes | **open** |
| SortAccelTable |  | yes | **open** |
| StopFileServerProcess |  | yes | **open** |
| StopService |  | yes | **open** |
| StopServiceCmd |  | yes | **open** |
| StopServiceSignalHandler_Child |  | yes | **open** |
| StopServiceSignalHandler_MainServer |  | yes | **open** |
| StoreAccelTable |  | yes | **open** |
| str_to_bin |  | yes | **open** |
| strcmpci |  | yes | **open** |
| strcount |  | yes | **open** |
| string_to_hexa |  | yes | **open** |
| string_to_property |  | yes | **open** |
| StringFromName |  | yes | **open** |
| StringToAttr |  | yes | **open** |
| StringToItem |  | yes | **open** |
| stringtotype |  | yes | **open** |
| strinsert |  | yes | **open** |
| StripUnixPath |  | yes | **open** |
| strong_key_does_not_exists |  | yes | **open** |
| SubtractRootSizes |  | yes | **open** |
| SubtreeSizeUtility |  | yes | **open** |
| SuspiciousXnsNameInEntry |  | yes | **open** |
| TableEntryFilename |  | yes | **open** |
| TempAttrToOrdering |  | yes | **open** |
| TerminateVolumeSessions |  | yes | **open** |
| termset |  | yes | **open** |
| TheOnlyPid |  | yes | **open** |
| TIisprint |  | yes | **open** |
| TimeStampCurrentContext |  | yes | **open** |
| to_external_handle |  | yes | **open** |
| ToLower |  | yes | **open** |
| TPN_equal |  | yes | **open** |
| TranslateIndex |  | yes | **open** |
| TranslatePrompt |  | yes | **open** |
| TraverseSTTree |  | yes | **open** |
| typetostring |  | yes | **open** |
| unix_raise |  | yes | **open** |
| unix_to_xnstime |  | yes | **open** |
| UnixToXnsName |  | yes | **open** |
| UnixToXnsPathname |  | yes | **open** |
| unlock_allocation_table |  | yes | **open** |
| unlock_context |  | yes | **open** |
| unlock_context_and_allocation |  | yes | **open** |
| unlock_current_context |  | yes | **open** |
| unlock_file_locks |  | yes | **open** |
| UnlockXNSVolumeLocation |  | yes | **open** |
| UnMaskPosition |  | yes | **open** |
| UnsetFileModeBit |  | yes | **open** |
| UnsetGroupExecBit |  | yes | **open** |
| UnsetWorldExecBit |  | yes | **open** |
| UnsetXNSDefaultsFromEnv |  | yes | **open** |
| UpdateAccessFromEntry |  | yes | **open** |
| UpdateAttributeFile |  | yes | **open** |
| UpdateContextAccessRights |  | yes | **open** |
| UpdateEntryFromAccess |  | yes | **open** |
| UpdateEntryInAccelTable |  | yes | **open** |
| UpdateEntryPosition |  | yes | **open** |
| UpdateMembershipCache |  | yes | **open** |
| UpdateUnixPathForFileID |  | yes | **open** |
| uppercase |  | yes | **open** |
| uppercasen |  | yes | **open** |
| user_prompt |  | yes | **open** |
| UserMatches |  | yes | **open** |
| UserToAttr |  | yes | **open** |
| vcsc |  | yes | **open** |
| verifier_from_context |  | yes | **open** |
| verifier_to_context |  | yes | **open** |
| VerifyLicence |  | yes | **open** |
| WeLockedContext |  | yes | **open** |
| WildCardInName |  | yes | **open** |
| WriteAttribute |  | yes | **open** |
| WriteProfile |  | yes | **open** |
| WriteResultToLog |  | yes | **open** |
| xns_ctime |  | yes | **open** |
| xns_to_unixtime |  | yes | **open** |
| XNSCatFF00 |  | yes | **open** |
| XNSFormatTime |  | yes | **open** |
| XNSMatch |  | yes | **open** |
| XNSVolumeLocation |  | yes | **open** |
| XOR_64_Bit |  | yes | **open** |

## gapbase-p3.v3: GAP 3 server (SDS 12 copy stripped) (1/52)

Drongo: src/xns/gap.rs

| Function | SDS 12 | SDS 14 | Status |
|---|---|---|---|
| Allocate |  | yes | **open** |
| cour_active |  | yes | **open** |
| cour_addr_req |  | yes | **open** |
| cour_bdt_finish |  | yes | **open** |
| cour_bdt_fork |  | yes | **open** |
| cour_begin_passthru |  | yes | **open** |
| cour_begin_passthru_when_idle |  | yes | **open** |
| cour_client_request |  | yes | **open** |
| cour_close_conn |  | yes | **open** |
| cour_del_value |  | yes | **open** |
| cour_end_passthru |  | yes | **open** |
| cour_enter_service |  | yes | **open** |
| cour_establish_conn |  | yes | **open** |
| cour_establish_service |  | yes | **open** |
| cour_get_ret |  | yes | **open** |
| cour_get_value |  | yes | **open** |
| cour_handoff_fork |  | yes | **open** |
| cour_open_fd |  | yes | **open** |
| cour_poll_service |  | yes | **open** |
| cour_quiet |  | yes | **open** |
| cour_quit_service |  | yes | **open** |
| cour_raise |  | yes | **open** |
| cour_register_helper |  | yes | **open** |
| cour_rem_addr_req |  | yes | **open** |
| cour_reset_uid |  | yes | **open** |
| cour_retrieve_item |  | yes | **open** |
| cour_send_call |  | yes | **open** |
| cour_send_call_get_ret |  | yes | **open** |
| cour_send_noproc_return |  | yes | **open** |
| cour_send_return |  | yes | **open** |
| cour_server_countdown |  | yes | **open** |
| cour_set_value |  | yes | **open** |
| cour_special_handoff_fork |  | yes | **open** |
| cour_timer |  | yes | **open** |
| Deallocate |  | yes | **open** |
| Gap3_Create |  | yes | checked (terminal session kinds, two transports, service, errors 0/2/17/19/20) |
| Gap3_Delete |  | yes | **open** |
| Gap3_Reset |  | yes | **open** |
| get_pty_name |  | yes | **open** |
| handle_child |  | yes | **open** |
| interrupt |  | yes | **open** |
| main |  | yes | **open** |
| netflush |  | yes | **open** |
| ptyflush |  | yes | **open** |
| rmut |  | yes | **open** |
| server_Gap3_Create |  | yes | **open** |
| server_Gap3_Delete |  | yes | **open** |
| server_Gap3_establish_another |  | yes | **open** |
| server_Gap3_Reset |  | yes | **open** |
| t_snd_mediumup |  | yes | **open** |
| telnet |  | yes | **open** |
| wsname |  | yes | **open** |

## scsx-58adm: Executive (4/318)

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
| copy_file | yes | yes | **open** |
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
| etext | yes |  | **open** |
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
| get_tty | yes | yes | **open** |
| get_version | yes | yes | **open** |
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
| isalnum | yes |  | **open** |
| isalpha | yes |  | **open** |
| isascii | yes |  | **open** |
| isatty | yes |  | **open** |
| iscntrl | yes |  | **open** |
| isdigit | yes |  | **open** |
| isgraph | yes |  | **open** |
| islower | yes |  | **open** |
| isprint | yes |  | **open** |
| ispunct | yes |  | **open** |
| isspace | yes |  | **open** |
| isupper | yes |  | **open** |
| isxdigit | yes |  | **open** |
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
| start | yes |  | **open** |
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
| termset | yes | yes | **open** |
| textdomain | yes |  | **open** |
| time | yes |  | **open** |
| timegm | yes |  | **open** |
| timelocal | yes |  | **open** |
| timeoff | yes |  | **open** |
| toascii | yes |  | **open** |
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

## sdsbase-init_genesis: Genesis (0/29)

Drongo: src/genesis.rs

| Function | SDS 12 | SDS 14 | Status |
|---|---|---|---|
| a2i | yes | yes | **open** |
| activateinr | yes | yes | **open** |
| etext | yes |  | **open** |
| fx_init_net | yes | yes | **open** |
| get_genesis_filename |  | yes | **open** |
| get_system_dir |  | yes | **open** |
| getnetworkid | yes | yes | **open** |
| hex_digit | yes | yes | **open** |
| hex_val | yes | yes | **open** |
| isalnum | yes |  | **open** |
| isalpha | yes |  | **open** |
| isascii | yes |  | **open** |
| iscntrl | yes |  | **open** |
| isdigit | yes |  | **open** |
| isgraph | yes |  | **open** |
| islower | yes |  | **open** |
| isprint | yes |  | **open** |
| ispunct | yes |  | **open** |
| isspace | yes |  | **open** |
| isupper | yes |  | **open** |
| isxdigit | yes |  | **open** |
| main | yes | yes | **open** |
| rm_file | yes | yes | **open** |
| setnetworkid | yes | yes | **open** |
| start | yes |  | **open** |
| toascii | yes |  | **open** |
| usage | yes | yes | **open** |
| verify_dir | yes | yes | **open** |
| view_file | yes | yes | **open** |

## MailGV2Unix-gvxsend: GlobalView mail to Unix (SDS 12 only) (0/111)

Drongo: none

| Function | SDS 12 | SDS 14 | Status |
|---|---|---|---|
| add_hblklist | yes |  | **open** |
| allocaobj | yes |  | **open** |
| allochblk | yes |  | **open** |
| allocobj | yes |  | **open** |
| CopyNode | yes |  | **open** |
| CreateMenuList | yes |  | **open** |
| del_hblklist | yes |  | **open** |
| EncodeBase64 | yes |  | **open** |
| EqualProc | yes |  | **open** |
| etext | yes |  | **open** |
| expand_hp | yes |  | **open** |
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
| freehblk | yes |  | **open** |
| gc_free | yes |  | **open** |
| gc_init | yes |  | **open** |
| gc_malloc | yes |  | **open** |
| gc_malloc_atomic | yes |  | **open** |
| gc_printf | yes |  | **open** |
| gc_realloc | yes |  | **open** |
| gcollect | yes |  | **open** |
| get_current_sp | yes |  | **open** |
| GetCCField | yes |  | **open** |
| GetToField | yes |  | **open** |
| holdsigs | yes |  | **open** |
| init_hblklist | yes |  | **open** |
| init_size_map | yes |  | **open** |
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
| mark | yes |  | **open** |
| mark_all | yes |  | **open** |
| mark_regs | yes |  | **open** |
| mark_roots | yes |  | **open** |
| new_hblk | yes |  | **open** |
| OutputBase64Chunk | yes |  | **open** |
| PrintMenuOfFiles | yes |  | **open** |
| put_mark_stack_bottom | yes |  | **open** |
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
| reclaim | yes |  | **open** |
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
| save_regs_in_stack | yes |  | **open** |
| SendMail | yes |  | **open** |
| start | yes |  | **open** |
| sufficient_hb | yes |  | **open** |
| tl_mark | yes |  | **open** |
| tl_mark_all | yes |  | **open** |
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

## MailGV2Unix-gvxdecode: GlobalView mail decoding (SDS 12 only) (0/23)

Drongo: none

| Function | SDS 12 | SDS 14 | Status |
|---|---|---|---|
| char64 | yes |  | **open** |
| CopyData | yes |  | **open** |
| DecodeBase64 | yes |  | **open** |
| etext | yes |  | **open** |
| FindMessage | yes |  | **open** |
| GetFilename | yes |  | **open** |
| isalnum | yes |  | **open** |
| isalpha | yes |  | **open** |
| isascii | yes |  | **open** |
| iscntrl | yes |  | **open** |
| isdigit | yes |  | **open** |
| isgraph | yes |  | **open** |
| islower | yes |  | **open** |
| isprint | yes |  | **open** |
| ispunct | yes |  | **open** |
| isspace | yes |  | **open** |
| isupper | yes |  | **open** |
| isxdigit | yes |  | **open** |
| main | yes |  | **open** |
| MakeTempFileName | yes |  | **open** |
| ReadHeader | yes |  | **open** |
| start | yes |  | **open** |
| toascii | yes |  | **open** |

## etcxns-xnshelper: XNS helper (SDS 12 only) (0/313)

Drongo: n/a (Drongo has its own transport)

| Function | SDS 12 | SDS 14 | Status |
|---|---|---|---|
| abort | yes |  | **open** |
| access | yes |  | **open** |
| advertise_ch | yes |  | **open** |
| advertise_tr | yes |  | **open** |
| alarm | yes |  | **open** |
| Allocate | yes |  | **open** |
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
| CH_NameToString | yes |  | **open** |
| ch_retrieve_item | yes |  | **open** |
| CH_StringToName | yes |  | **open** |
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
| cour_addr_req | yes |  | **open** |
| cour_bdt_finish | yes |  | **open** |
| cour_bdt_fork | yes |  | **open** |
| cour_begin_passthru | yes |  | **open** |
| cour_begin_passthru_when_idle | yes |  | **open** |
| cour_client_request | yes |  | **open** |
| cour_close_conn | yes |  | **open** |
| cour_del_value | yes |  | **open** |
| cour_end_passthru | yes |  | **open** |
| cour_enter_service | yes |  | **open** |
| cour_establish_conn | yes |  | **open** |
| cour_establish_service | yes |  | **open** |
| cour_get_ret | yes |  | **open** |
| cour_get_value | yes |  | **open** |
| cour_handoff_fork | yes |  | **open** |
| cour_open_fd | yes |  | **open** |
| cour_poll_service | yes |  | **open** |
| cour_quiet | yes |  | **open** |
| cour_quit_service | yes |  | **open** |
| cour_raise | yes |  | **open** |
| cour_register_helper | yes |  | **open** |
| cour_rem_addr_req | yes |  | **open** |
| cour_reset_uid | yes |  | **open** |
| cour_retrieve_item | yes |  | **open** |
| cour_send_call | yes |  | **open** |
| cour_send_call_get_ret | yes |  | **open** |
| cour_send_noproc_return | yes |  | **open** |
| cour_send_return | yes |  | **open** |
| cour_server_countdown | yes |  | **open** |
| cour_set_value | yes |  | **open** |
| cour_special_handoff_fork | yes |  | **open** |
| cour_timer | yes |  | **open** |
| ctime | yes |  | **open** |
| Deallocate | yes |  | **open** |
| decimal_round | yes |  | **open** |
| double_to_decimal | yes |  | **open** |
| dup | yes |  | **open** |
| dup2 | yes |  | **open** |
| econvert | yes |  | **open** |
| endhostent | yes |  | **open** |
| etext | yes |  | **open** |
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
| isalnum | yes |  | **open** |
| isalpha | yes |  | **open** |
| isascii | yes |  | **open** |
| isatty | yes |  | **open** |
| iscntrl | yes |  | **open** |
| isdigit | yes |  | **open** |
| isgraph | yes |  | **open** |
| islower | yes |  | **open** |
| isprint | yes |  | **open** |
| ispunct | yes |  | **open** |
| isspace | yes |  | **open** |
| isupper | yes |  | **open** |
| isxdigit | yes |  | **open** |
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
| start | yes |  | **open** |
| start_float | yes |  | **open** |
| str_to_bin | yes |  | **open** |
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
| toascii | yes |  | **open** |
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

