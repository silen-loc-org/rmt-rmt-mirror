class Counter(var step: Int) {
    private var total: Int = 0

    fun next(): Int {
        total += step
        return total
    }
}

fun main() {
    val c = Counter(2)
    c.next()
    println(c.next())
    c.step = 5
    println(c.next())
}
