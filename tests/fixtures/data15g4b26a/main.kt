data class Box(val a: Long?, val b: String?, val c: Int)

fun main(args: Array<String>) {
    val x = Box(1L, null, 2)
    println(x.a)
    println(x.b)
    println(x.copy(b = "y"))
    println(x.hashCode())
    println(x == Box(1L, null, 2))
}
