sealed class Ev(val at: Int) {
    class Tick(at: Int) : Ev(at)
    class Finish(at: Int, val job: String) : Ev(at)
}

class Sim {
    val log = StringBuilder()

    fun run(e: Ev) {
        when (e) {
            is Ev.Tick -> log.append(e.at)
            is Ev.Finish -> log.append(e.job)
        }
    }

    fun first(e: Ev): Int {
        if (e is Ev.Tick) return e.at
        return 0
    }
}

fun main() {
    val s = Sim()
    s.run(Ev.Tick(3))
    s.run(Ev.Finish(4, "a"))
    println(s.log)
    println(s.first(Ev.Tick(9)))
}
