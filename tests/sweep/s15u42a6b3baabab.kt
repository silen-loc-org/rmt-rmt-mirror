// Any-typed contains/in on collections and ranges: must resolve to the Iterable/Collection
// extension (CollectionsKt.contains), not ClosedRange.contains.
fun main() {
    val li: List<Int> = listOf(1, 2, 3)
    val ml: MutableList<Int> = mutableListOf(4, 5, 6)
    val ss: Set<String> = setOf("a", "b")
    val cs: Collection<*> = listOf(1, "x")
    val ir = 1..10
    val cr = 'a'..'f'
    val a1: Any = 2
    val a2: Any = 7
    val a3: Any = "a"
    val a4: Any = 'c'
    println(li.contains(a1))
    println(li.contains(a2))
    println(ml.contains(a1))
    println(ml.contains(5))
    println(ml.contains(a2))
    println(ss.contains(a3))
    println(ss.contains(a1))
    println(cs.contains(a1))
    println(cs.contains("x"))
    println(ir.contains(a1))
    println(ir.contains(a2))
    println(cr.contains(a4))
    println(cr.contains(a1))
    println(a1 in li)
    println(a2 in ml)
    println(a3 in ss)
    println(a4 in cr)
    println(a1 in ir)
}
