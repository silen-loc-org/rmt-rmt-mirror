class Box(val name: String, val size: Int = name.length + 2) {
    fun grow(by: Int = 1): Int = size + by
    fun scaled(factor: Int = size): Int = factor * size
}

fun main() {
    val b = Box("abc")
    println(b.grow())
    println(b.grow(5))
    println(b.scaled())
    println(Box("x", 4).grow())
}
