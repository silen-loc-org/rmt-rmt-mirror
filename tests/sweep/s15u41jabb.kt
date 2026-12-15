sealed class Ev {
    class Add(val n: Int) : Ev()
    class Pull : Ev()
}
class Q(val l: ArrayDeque<String>) {
    var n = 0
    fun s(x: String) { n += x.length }
    fun b(e: Ev) {
        when (e) {
            is Ev.Add -> n++
            is Ev.Pull -> l.removeFirstOrNull()?.let { s(it) }
        }
    }
    fun d(e: Ev) {
        when (e) {
            is Ev.Add -> n++
            else -> l.removeFirstOrNull()?.let { s(it) }
        }
    }
}
class W {
    var t = 0
    fun single(k: Int) {
        when (k) {
            1 -> { t = 7 }
        }
    }
    fun loop(k: Int) {
        for (i in 0 until k) {
            when (i) {
                1 -> { t += i }
            }
        }
    }
}
fun main() {
    val q = Q(ArrayDeque(listOf("ab", "c", "def", "g")))
    q.b(Ev.Pull()); q.b(Ev.Add(1)); q.d(Ev.Pull()); q.d(Ev.Add(2)); q.b(Ev.Pull())
    println("n=${q.n} left=${q.l.size}")
    val w = W()
    w.single(1); w.single(2); w.loop(4)
    println("t=${w.t}")
}
