class Box(val n: Int, val s: String) {
    fun apply1(f: (Int) -> Int): Int = f(1)
    fun coerce(): Int = apply1(n::coerceAtLeast)
    fun addTo(): Int = apply1(n::addTo)
    fun getAt(): Char = applyS(s::get)
    fun applyS(f: (Int) -> Char): Char = f(0)
}

fun Int.addTo(x: Int) = this + x

fun main() {
    val b = Box(5, "hello")
    println(b.coerce())
    println(b.addTo())
    println(b.getAt())
}
