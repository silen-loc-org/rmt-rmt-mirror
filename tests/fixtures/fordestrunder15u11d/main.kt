// A `for` that destructures with `_`: a `for` over only `_` casts the element and pops it, with no component read
// (`checkcast Pair; pop`), and one named component reads the element on the stack (no temporary).
data class T3(val a: Int, val b: Int, val c: Int)

fun count(list: List<Pair<String, Int>>): Int {
    var n = 0
    for ((_, _) in list) n++
    return n
}

fun arrayOnly() {
    for ((_, _) in arrayOf(Pair(1, 2))) println("y")
}

fun triple() {
    for ((_, _, _) in listOf(T3(1, 2, 3))) println("z")
}

fun lastOfTriple() {
    for ((_, _, c) in listOf(T3(1, 2, 3))) println(c)
}

fun secondOfPair() {
    for ((_, b) in listOf(Pair(1, 2))) println(b)
}

fun main() {
    for ((_, _) in listOf(Pair(1, 2))) println("x")
    arrayOnly()
    triple()
    lastOfTriple()
    secondOfPair()
    println(count(listOf(Pair("a", 1), Pair("b", 2))))
}
