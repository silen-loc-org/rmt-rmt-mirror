// Library shapes over value classes of the module: a Map.Entry and a Pair of value classes mapped to a Pair and to a
// value class (row 15u39e10a2b), a Pair's erased property read as the value class, sortedBy/sortedByDescending over a
// plain generic class, mapValues, maxBy, count and sumOf over value classes.
@JvmInline
value class Sku(val code: String)

@JvmInline
value class Qty(val units: Int)

@JvmInline
value class EventId(val seq: Long)

@JvmInline
value class Score(val points: Int)

class Event<T>(val id: EventId, val kind: String, val data: T)

fun main() {
    val bins = mapOf(Pair(Sku("a"), Qty(1)), Pair(Sku("b"), Qty(2)))
    val snap = bins.entries.map { Pair(it.key, it.value) }
    println(snap.map { it.first.code })
    val l = listOf(Pair(Sku("x"), Qty(3)))
    println(l.map { it.second.units })
    println(l.map { it.first })
    val a: Sku = l[0].first
    println(a.code)

    val events = listOf(
        Event(EventId(1L), "a", "xx"),
        Event(EventId(2L), "b", ""),
        Event(EventId(3L), "c", "yyy"),
    )
    println(events.sortedByDescending { it.id.seq }.map { it.kind })
    println(events.sortedBy { it.id.seq }.map { it.data })
    println(events.groupBy { it.data.isEmpty() }.mapValues { it.value.map { e -> e.id.seq } })

    val boxes = listOf(Score(3), Score(7), Score(0))
    println(boxes.maxBy { it.points })
    val skus = listOf(Sku("a"), Sku("bb"), Sku("ccc"))
    println(skus.count { it.code.length > 1 })
    println(skus.maxBy { it.code.length })

    val cs = listOf(Score(5), Score(-7))
    println(cs.sumOf { it.points })
    println(cs.sumOf { it.points.toLong() })
}
