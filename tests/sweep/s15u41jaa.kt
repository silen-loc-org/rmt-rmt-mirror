sealed class Ev(val at: Int) {
    class Arrive(at: Int, val job: String, val work: Int) : Ev(at)
    class Finish(at: Int, val job: String) : Ev(at)
    class Tick(at: Int) : Ev(at)

    override fun toString(): String = when (this) {
        is Arrive -> "arrive($job@$at,w=$work)"
        is Finish -> "finish($job@$at)"
        is Tick -> "tick@$at"
    }

    fun shifted(): Int = when (this) {
        is Arrive -> at + work
        is Finish -> at * 2
        is Tick -> at
    }
}

fun main() {
    val evs = listOf(Ev.Arrive(1, "a", 4), Ev.Finish(2, "b"), Ev.Tick(3))
    for (e in evs) println("$e ${e.shifted()}")
}
