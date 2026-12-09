class Box(val n: Int) {
    fun apply1(f: (Int) -> Int): Int = f(1)
    fun applyS(f: () -> String): String = f()
    fun plusN(): Int = apply1(n::plus)
    fun minusN(): Int = apply1(n::minus)
    fun compareN(): Int = apply1(n::compareTo)
    fun stringN(): String = applyS(n::toString)
}

class DBox(val d: Double) {
    fun applyD(f: (Double) -> Double): Double = f(1.0)
    fun timesD(): Double = applyD(d::times)
}

fun main() {
    println(Box(5).plusN())
    println(Box(5).minusN())
    println(Box(5).compareN())
    println(Box(5).stringN())
    println(DBox(2.0).timesD())
}
