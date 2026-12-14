fun one(): Int {
    var n = 0
    while (true) { n++; if (n > 3) break }
    return n
}

fun two(): Int {
    var n = 0
    while (true) { n++
        if (n > 5) break }
    return n
}

fun three(pop: () -> Int?): Int {
    val out = ArrayList<Int>()
    while (true) out.add(pop() ?: break)
    return out.size
}

fun four(): Int {
    var n = 0
    while (true) {
        n++
        if (n > 7) break
    }
    return n
}

fun main() {
    println(one())
    println(two())
    println(three { null })
    println(four())
}
