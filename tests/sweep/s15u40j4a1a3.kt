fun n(i: Int) {
    println((i + 1) as? Any?)
    println((i + 1) as? Number?)
    println((i + 1) as? Comparable<Int>?)
    println((i + 1) as? Any)
    println((i + 1) as? Number)
}
fun ln(l: Long) { println((l + 1L) as? Number?) }
fun cc(c: Char) { println((c.code + 1).toChar() as? Comparable<Char>?) }
fun main() {
    n(3)
    ln(3L)
    cc('a')
}
