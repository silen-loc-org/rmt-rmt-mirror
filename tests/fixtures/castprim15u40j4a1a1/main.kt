fun lNumber() { val i = 5; println(i as? Number) }
fun lAny() { val i = 5; println(i as? Any) }
fun lComparable() { val i = 5; println(i as? Comparable<Int>) }
fun lAnyNullable() { val i = 5; println(i as? Any?) }
fun lNumberNullable() { val i = 5; println(i as? Number?) }
fun lLong() { val l = 5L; println(l as? Number) }
fun lDouble() { val d = 2.5; println(d as? Comparable<Double>) }
fun lChar() { val c = 'c'; println(c as? Number) }
fun lSerializable() { val i = 5; println(i as? java.io.Serializable) }
fun pNumber(i: Int) { println(i as? Number) }
fun pAny(i: Int) { println(i as? Any) }
fun lUse(i: Int) { val j = i; println(j as? Number) }
fun main() {
    lNumber()
    lAny()
    lComparable()
    lAnyNullable()
    lNumberNullable()
    lLong()
    lDouble()
    lChar()
    lSerializable()
    pNumber(3)
    pAny(3)
    lUse(3)
}
