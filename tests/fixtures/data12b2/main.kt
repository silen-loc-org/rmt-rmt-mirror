data class Box(val a: Int, val b: String, val c: Int) {
    fun show(): String = "box $b"
}

fun main() {
    println(Box(1, "x", 2).c)
    println(Box(1, "x", 2).show())
    println(Box(3, "y", 4).toString())
    println(Box(3, "y", 4).hashCode())
    println(Box(5, "z", 6).component2())
}
