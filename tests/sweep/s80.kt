class C(val v: Int) : Comparable<C> { override fun compareTo(other: C) = v - other.v }
fun main() { println(C(3) > C(2)); println(listOf(C(5), C(1)).minOrNull()?.v) }
