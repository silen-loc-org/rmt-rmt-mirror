class Temp private constructor(val c: Double) { companion object { fun ofF(f: Double) = Temp((f - 32) * 5 / 9); const val ZERO = 0 } }

class Scale(val k: Int) {
    companion object {
        const val ONE = 1
        fun twice(n: Int) = n * 2
        const val TWO = 2
        fun thrice(n: Int) = n * 3
    }
}

fun main() {
    println(Temp.ofF(212.0).c)
    println(Temp.ZERO)
    println(Scale.twice(Scale.ONE) + Scale.thrice(Scale.TWO))
}
