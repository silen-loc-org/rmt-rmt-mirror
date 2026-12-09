fun a(): Double = 2.5 + 2
fun b(): Float = 2.5f * 2
fun c(): Double = 1.0 / 0
fun d(): Double = 1 / 0.0
fun e(): Double = 1.0 % 0
fun f(): Int = 1 / 0
fun g(): Double = 7.5 % 2
fun h(): Double = -(2.5 + 1)
fun i(): Long = 1L + 2
fun j(): Long = 3 * 2L
fun k(): Int = 2.5.toInt()
fun l(): Long = 2.7f.toLong()
fun m(): Double = 1.5 + 2.5f
fun n(): Double = 3L / 2.0f.toDouble()
fun o(): Long = 1L shl 3
fun p(): Long = 6L and 3L
fun q(): Double = 0.1 + 0.2
fun r(): Double = Double.MAX_VALUE * 2
fun s(): Double = 0.0 * -1
fun t(): Float = 1.0f / 3
fun u(): Boolean = 2.5 < 3
fun v(): Double = (2.5 + 2) * 2
fun w(): Long = 1L / 0
fun x(): Float = 2.5f + 0.5f
fun y(): Double = 2.5 - 2.5
fun z(): Int = (2.5 + 2).toInt()
const val K = 2.5 + 2
fun kk(): Double = K * 2
fun main() {
    println(a()); println(b()); println(c()); println(d()); println(e()); println(g()); println(h())
    println(i()); println(j()); println(k()); println(l()); println(m()); println(n()); println(o()); println(p())
    println(q()); println(r()); println(s()); println(t()); println(u()); println(v()); println(x()); println(y()); println(z()); println(kk())
    println(shortPlus()); println(byteOperand()); println(charCode()); println(charCodeInt()); println(narrowing()); println(saturate()); println(truncateLong()); println(nanOperand()); println(shifts()); println(intShifts()); println(longConvert())
}

fun shortPlus(): Int = 2.toShort() + 3
fun byteOperand(): Double = 1.0 + 2.toByte()
fun charCode(): Double = 3 + 'a'.code * 0.5
fun charCodeInt(): Int = 'a'.code + 1
fun narrowing(): Int = 2.toByte().toInt() + 3
fun saturate(): Int = (1e20).toInt()
fun truncateLong(): Long = (-1e30).toLong()
fun nanOperand(): Double = Double.NaN + 1
fun shifts(): Long = 1L shl 40 or 3L
fun intShifts(): Int = 1 shl 33 xor 7
fun longConvert(): Double = 1.5 * (1 shl 40).toLong().toDouble()

