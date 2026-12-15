sealed class Ev {
    class Pull : Ev()
    class Push(val v: Int) : Ev()
    class Other : Ev()
}

class Sink {
    var n = 0
    var m = 10
    val l = ArrayList<Int>()
    val out = ArrayList<String>()
    fun s(v: Int) {
        out.add("s$v")
    }
    fun c(e: Ev) {
        if (e is Ev.Pull) l.removeFirstOrNull()?.let { s(it) } else n++
    }
    fun d(e: Ev) {
        if (e is Ev.Push) l.add(e.v) else m++
    }
    fun f(e: Ev) {
        if (e is Ev.Pull) l.removeFirstOrNull()?.let { s(it) } else { n += 2 }
    }
}

fun main() {
    val k = Sink()
    k.l.add(5)
    k.c(Ev.Pull())
    k.c(Ev.Pull())
    k.c(Ev.Other())
    k.d(Ev.Push(7))
    k.d(Ev.Other())
    k.f(Ev.Pull())
    k.f(Ev.Other())
    println(k.n)
    println(k.m)
    println(k.out)
    println(k.l)
}
