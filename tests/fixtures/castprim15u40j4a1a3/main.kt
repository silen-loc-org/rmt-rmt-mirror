fun cAnyNullable(i: Int) { println((i + 1) as? Any?) }
fun cNumberNullable(i: Int) { println((i + 1) as? Number?) }
fun cComparableNullable(i: Int) { println((i + 1) as? Comparable<Int>?) }
fun cLongNumberNullable(l: Long) { println((l + 1L) as? Number?) }
fun cCharComparableNullable(c: Char) { println((c.code + 1).toChar() as? Comparable<Char>?) }
fun main() {
    cAnyNullable(3)
    cNumberNullable(3)
    cComparableNullable(3)
    cLongNumberNullable(3L)
    cCharComparableNullable('a')
}
