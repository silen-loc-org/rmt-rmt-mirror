class Countdown(private var n: Int) : Iterator<Int> {
    override fun hasNext(): Boolean = n > 0
    override fun next(): Int {
        if (!hasNext()) throw NoSuchElementException("done")
        return n--
    }
}

fun main() {
    val it = Countdown(4)
    it.next()
    println("x")
    try {
        it.next()
    } catch (e: NoSuchElementException) {
        println("end")
    }
    val v = try {
        it.next()
    } catch (e: NoSuchElementException) {
        0
    }
    println(v)
    it.next()
}
