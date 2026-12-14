import java.util.ArrayDeque

fun fill(q: ArrayDeque<Int>, out: ArrayList<Int>) {
    val node = q.poll()
    out.add(node)
}

fun main() {
    val q = ArrayDeque<Int>()
    q.offer(2)
    val out = ArrayList<Int>()
    fill(q, out)
    println(out)
}
