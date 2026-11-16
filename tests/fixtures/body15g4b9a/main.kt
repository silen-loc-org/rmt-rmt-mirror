class Counter(val start: Int) {
    private val step = start + 1
    val doubled: Int = step * 2
    fun next(): Int = step + start
}

fun main() {
    val c = Counter(3)
    println(c.next())
    println(c.doubled)
}
