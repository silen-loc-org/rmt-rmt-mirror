// A `for` loop variable of a primitive element of a Java collection (`ArrayList<Int>`, `ArrayList<Long>`, `HashMap<String, Int>.values`)
// is a platform value stored unboxed in a primitive slot; `println(v)` and `print(v)` read it in place.
import java.util.ArrayList
import java.util.HashMap

class Q {
    fun a(list: ArrayList<Int>) { for (v in list) println(v) }
    fun b(list: ArrayList<Long>) { for (v in list) println(v) }
    fun c(m: HashMap<String, Int>) { for (v in m.values) println(v) }
    fun d(list: ArrayList<Int>) { for (v in list) print(v) }
    fun e(list: ArrayList<Int>) { for (v in list) { println(v); println(v + 1) } }
    fun f(list: ArrayList<Double>) { for (v in list) println(v) }
}

fun main() {
    val list = ArrayList<Int>()
    list.add(1)
    list.add(2)
    val longs = ArrayList<Long>()
    longs.add(5L)
    val m = HashMap<String, Int>()
    m["x"] = 7
    val doubles = ArrayList<Double>()
    doubles.add(1.5)
    val q = Q()
    q.a(list)
    q.b(longs)
    q.c(m)
    q.d(list)
    q.e(list)
    q.f(doubles)
    println(list.size)
}
