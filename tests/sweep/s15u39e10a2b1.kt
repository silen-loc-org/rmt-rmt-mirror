// Row 15u39e10a2b1: data class members over value class fields (`-impl` statics, mangled componentN and copy),
// a user generic class over a value class (`Box<Meters>` in `sumOf`, a lifted position), and a SAM whose
// method returns `kotlin.Result` (mangled `h-<hash>`, the implementation returns the underlying value).
@JvmInline
value class EventId(val seq: Long)

@JvmInline
value class Meters(val v: Int)

data class Holder(val id: EventId, val n: Int)

class Box<T>(val content: T)

fun sumMeters(boxes: List<Box<Meters>>): Int = boxes.sumOf { it.content.v }

fun interface Handler {
    fun handle(x: Int): Result<String>
}

fun use(h: Handler): String {
    val r = h.handle(1)
    r.onSuccess { println("ok $it") }
    r.onFailure { println("fail ${it.message}") }
    return "done"
}

fun main() {
    val h = Holder(EventId(1L), 2)
    println(h)
    println(h.hashCode() == Holder(EventId(1L), 2).hashCode())
    println(h == Holder(EventId(1L), 2))
    println(h.copy(n = 5))
    println(h.copy(id = EventId(9L)))
    println(h.component1())
    println(sumMeters(listOf(Box(Meters(3)), Box(Meters(7)))))
    println(use(Handler { x -> if (x > 0) Result.success("a$x") else Result.failure(IllegalStateException("b")) }))
    println(use(Handler { x -> Result.failure(IllegalStateException("neg $x")) }))
}
