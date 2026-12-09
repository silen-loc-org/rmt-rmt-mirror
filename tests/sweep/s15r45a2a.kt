// Row 15r45a2: a `for` over a progression value that is a local or parameter, run on the JVM.
fun sumStep(n: Int): Int {
    val r = 0..n step 3
    var total = 0
    for (i in r) total += i
    return total
}

fun walk(n: Int) {
    val r = n downTo 0
    for (i in r) {
        if (i == 1) continue
        print(i)
        print(";")
    }
    println("")
}

fun sumParam(r: IntProgression): Int {
    var total = 0
    for (i in r) total += i * 2
    return total
}

fun letters() {
    val r = 'a'..'d'
    for (c in r) {
        if (c == 'c') break
        print(c)
    }
    println("")
}

fun longs(n: Long): Long {
    val r = 1L..n
    var total = 0L
    for (x in r) total += x
    return total
}

fun main() {
    println(sumStep(10))
    walk(4)
    println(sumParam(0..6 step 2))
    letters()
    println(longs(5L))
    val declared: IntProgression = 0..3
    var s = 0
    for (i in declared) s += i
    println(s)
}
