fun count(n: Int): Int {
    var i = 0
    do {
        i++
    } while (i < n)
    return i
}

fun brk(n: Int): Int {
    var i = 0
    do {
        i++
        if (i == 2) continue
        if (i == 5) break
    } while (i < n)
    return i
}

fun step(n: Int): Int {
    var i = 0
    do {
        val next = i + 1
        i = next
    } while (next < n)
    return i
}

fun main() {
    println(count(3))
    println(brk(10))
    println(step(4))
}
