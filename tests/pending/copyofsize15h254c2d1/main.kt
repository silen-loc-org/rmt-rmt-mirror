val prop = arrayOf("p", "q")

fun paramSize(d: Array<String>): Int = d.copyOf().size

fun main() {
    val d = arrayOf("a", "b")
    println(d.copyOf().size)
    println(prop.copyOf().size)
    println(paramSize(d))
    println(d.copyOf(3).size)
    println(d.copyOfRange(0, 1).size)
    val ints = intArrayOf(1, 2, 3)
    println(ints.copyOf().size)
}
