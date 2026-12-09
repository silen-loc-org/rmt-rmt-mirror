fun a1(c: Char): Int = c.code - 1
fun a2(d: Char): Int = 1 - d.code
fun a3(c: Char, d: Char): Int = c.code + d.code
fun a4(c: Char, d: Char): Int = d.code - c.code
fun a5(c: Char, d: Char): Int = c.code - d.code - 1
fun a6(c: Char, d: Char): Int = c.code + 1
fun a7(c: Char): Int = c.code
fun a8(x: Int, y: Int): Int = x - y
fun a9(c: Char, d: Char): Int { val r = c.code - d.code; return r }
fun main() {}
