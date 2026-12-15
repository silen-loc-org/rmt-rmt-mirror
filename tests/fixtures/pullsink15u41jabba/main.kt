sealed class Ev {
    class Pull : Ev()
    class Other : Ev()
}

class Sink {
    var n = 0
    val l = ArrayList<Int>()
    fun s(v: Int) {
        println(v)
    }
    fun c(e: Ev) {
        if (e is Ev.Pull) l.removeFirstOrNull()?.let { s(it) } else n++
    }
}

fun main() {
    val k = Sink()
    k.l.add(5)
    k.c(Ev.Pull())
    k.c(Ev.Pull())
    k.c(Ev.Other())
    println(k.n)
}
