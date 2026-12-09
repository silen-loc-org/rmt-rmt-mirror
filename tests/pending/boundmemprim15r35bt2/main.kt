class Box(val n: Int) {
    fun apply1(f: (Int) -> Int): Int = f(1)
    fun plusN(): Int = apply1(n::plus)
}

fun main() {
    println(Box(5).plusN())
}
