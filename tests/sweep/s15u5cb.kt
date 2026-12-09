// Row 15u5c: a single part of a template is `String.valueOf` of its own primitive type.
fun main() {
    val b: Byte = -3
    val s: Short = 7
    val c: Char = 'q'
    val l: Long = 5L
    val f: Float = 1.5f
    val d: Double = 2.5
    val z: Boolean = false
    println("$b")
    println("$s")
    println("$c")
    println("$l")
    println("$f")
    println("$d")
    println("$z")
    println("${b + 1}")
    println("${s - 1}")
}
