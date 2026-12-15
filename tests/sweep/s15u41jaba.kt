// Smart-cast receivers of properties: one declared on the static type (read with no cast), one
// declared on the subclass (cast), in a log built from `when` branches and an `if (is)` test.
sealed class Ev(val at: Int, val tag: String) {
    class Tick(at: Int) : Ev(at, "tick")
    class Finish(at: Int, val job: String) : Ev(at, "finish")
    open class Mark(at: Int, val label: String) : Ev(at, "mark")
    class Named(at: Int, label: String) : Mark(at, label)
}

class Trace {
    val log = StringBuilder()

    fun record(e: Ev) {
        when (e) {
            is Ev.Tick -> log.append(e.at)
            is Ev.Finish -> log.append(e.job).append(e.at)
            is Ev.Mark -> log.append(e.label).append(e.tag)
        }
        log.append(';')
    }

    fun first(e: Ev): Int {
        if (e is Ev.Tick) return e.at + e.tag.length
        return -1
    }
}

fun main() {
    val t = Trace()
    val events: List<Ev> = listOf(
        Ev.Tick(3),
        Ev.Finish(4, "a"),
        Ev.Mark(5, "m"),
        Ev.Named(6, "n"),
    )
    for (e in events.sortedBy { it.at }) t.record(e)
    println(t.log)
    println(events.map { t.first(it) })
    println(events.sumOf { it.at })
}
