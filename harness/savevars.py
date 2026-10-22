"""SAVEVARS.DAT's globals, read from the writer 7BEFC's code: (address,
length) in file order (src/save.rs VARS)."""


def vars_table(e):
    import capstone
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
    out, ebx, edx = [], None, None
    for i in md.disasm(e.read(0x7befc, 0x7c432 - 0x7befc), 0x7befc):
        if i.mnemonic == 'mov' and i.op_str.startswith('ebx, '):
            ebx = int(i.op_str.split(', ')[1], 0)
        if i.mnemonic == 'mov' and i.op_str.startswith('edx, '):
            edx = int(i.op_str.split(', ')[1], 0)
        if i.mnemonic == 'call' and i.op_str == '0xa0b42':
            out.append((edx, ebx))
            ebx = edx = None
    assert len(out) == 60
    return out
