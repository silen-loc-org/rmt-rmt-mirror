// A nullable local (`Int?`, `Long?`) stored and read in one function: kotlinc keeps every box of the local when one read is a
// reference use (`println(counter)` after `counter?.inc()`), and removes them all when every read unboxes (row 15r35aq15hb).
fun counted(start: Int?): Int? {
    var counter: Int? = start
    counter = counter!! + 1
    counter = counter?.inc()
    println(counter)
    return counter
}

fun smartAfterCheck(): Int? {
    var c: Int? = 0
    if (c != null) c = c + 1
    println(c)
    return c
}

fun assignedNull(): Int? {
    var c: Int? = null
    c = 5
    println(c + 1)
    return c
}

fun longProduct(): Long? {
    var l: Long? = 0L
    l = l!! * 2
    println(l)
    return l
}

fun main() {
    println(counted(0))
    println(smartAfterCheck())
    println(assignedNull())
    println(longProduct())
}
