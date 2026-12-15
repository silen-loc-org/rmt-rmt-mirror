sealed class Ev {
    class Pull : Ev()
    class Other : Ev()
}

class Sink {
    var n = 0
    var m = 0
    val l = ArrayList<Int>()
    fun s(v: Int) {
        println(v)
    }
    fun a(e: Ev) {
        if (e is Ev.Pull) {
            l.removeFirstOrNull()?.let { s(it) }
        } else n++
    }
    fun b(e: Ev) {
        if (e is Ev.Pull) n++ else m++
    }
    fun c(e: Ev) {
        if (e is Ev.Pull) {
            l.removeFirstOrNull()?.let { s(it) }
        } else {
            m++
        }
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
    println(k.n)
    println(k.m)
}
