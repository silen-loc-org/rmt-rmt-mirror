@JvmInline
value class Id(val v: Int)

fun take(i: Id): Int = i.v

fun main() {
    val dq = java.util.ArrayDeque<Id>()
    dq.add(Id(2))
    dq.add(Id(3))
    val p = dq.poll()
    println(p.v)
    val q = dq.poll()
    println(take(q))
}
