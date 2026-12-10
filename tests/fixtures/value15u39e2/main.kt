@JvmInline
value class Heading(val quarter: Int) {
    fun turnRight(): Heading = Heading((quarter + 1) % 4)
    override fun toString(): String = listOf("N", "E", "S", "W")[quarter]
}

fun main() {
    val h = Heading(1).turnRight()
    println(h)
    println(h.toString())
}
