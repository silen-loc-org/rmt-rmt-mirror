sealed class Ev {
    class Pull : Ev()
    class Other : Ev()
}

class Sink {
    var n = 0
    var m = 0
    var lg = 0L
    val l = ArrayList<Int>()
    fun s(v: Int) {
        println("s$v")
    }
    fun k(): Int = 5
    fun a(e: Ev) {
        if (e is Ev.Pull) {
            l.removeFirstOrNull()?.let { s(it) }
        } else n++
    }
    fun b(e: Ev) {
        if (e is Ev.Pull) n++ else m++
    }
    fun c(e: Ev) {
        if (e is Ev.Pull) n++ else { m++ }
    }
    fun d(e: Ev) {
        if (e is Ev.Pull) k() else m++
    }
    fun f(e: Ev) {
        if (e is Ev.Pull) lg++ else m++
    }
    fun g(e: Ev) {
        if (e is Ev.Pull) n++ else { lg++ }
    }
    fun h(e: Ev) {
        if (e is Ev.Pull) { n++ } else m++
        println(m)
    }
    fun i(e: Ev) {
        if (e is Ev.Pull) { l.removeFirstOrNull()?.let { s(it) } } else m++
    }
}

fun main() {
    val k = Sink()
    k.l.add(5)
    k.a(Ev.Pull())
    k.a(Ev.Pull())
    k.a(Ev.Other())
    k.b(Ev.Pull())
    k.b(Ev.Other())
    k.c(Ev.Other())
    k.d(Ev.Pull())
    k.f(Ev.Other())
    k.g(Ev.Other())
    k.h(Ev.Pull())
    k.l.add(7)
    k.i(Ev.Pull())
    k.i(Ev.Other())
    println(k.n)
    println(k.m)
    println(k.lg)
}
