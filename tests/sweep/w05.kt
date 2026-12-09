class Temp private constructor(val c: Double) { companion object { fun ofF(f: Double) = Temp((f - 32) * 5 / 9); const val ZERO = 0 } }
fun main() { println(Temp.ofF(212.0).c); println(Temp.ZERO) }
