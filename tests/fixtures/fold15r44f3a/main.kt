fun x(xs: List<Boolean>): Boolean = xs.fold(false) { acc, b -> acc xor b }
fun o(xs: List<Boolean>): Boolean = xs.fold(false) { acc, b -> acc || b }
fun a(xs: List<Boolean>): Boolean = xs.fold(true) { acc, b -> acc && b }
fun ch(xs: List<Char>): Char = xs.fold('a') { acc, c -> if (c > acc) c else acc }
fun sh(xs: List<Short>): Short = xs.fold(0.toShort()) { acc, s -> (acc + s).toShort() }
fun by(xs: List<Byte>): Byte = xs.fold(0.toByte()) { acc, s -> (acc + s).toByte() }
fun fl(xs: List<Float>): Float = xs.fold(0f) { acc, s -> acc + s }
fun s(xs: List<Int>): Int = xs.fold(0) { acc, x -> acc + x }
fun main() {
    println(x(listOf(true, true, true)))
    println(o(listOf(false, true)))
    println(a(listOf(true, false)))
    println(ch(listOf('x', 'b')))
    println(sh(listOf(1.toShort(), 2.toShort())))
    println(by(listOf(1.toByte(), 2.toByte())))
    println(fl(listOf(1f, 2f)))
    println(s(listOf(1, 2)))
}
