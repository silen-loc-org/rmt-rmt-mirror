sealed class SimEvent(val at: Int) {
    class Arrive(at: Int, val job: String, val work: Int) : SimEvent(at)
    class Finish(at: Int, val job: String) : SimEvent(at)
    class Tick(at: Int) : SimEvent(at)

    override fun toString(): String = when (this) {
        is Arrive -> "arrive($job@$at,w=$work)"
        is Finish -> "finish($job@$at)"
        is Tick -> "tick@$at"
    }
}

fun main() {
    println(SimEvent.Tick(3))
}
