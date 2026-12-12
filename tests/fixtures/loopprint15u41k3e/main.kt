import java.util.ArrayList
import java.util.HashMap

class Q {
    fun a(list: List<Int>) { for (v in list) println(v) }
    fun b(arr: IntArray) { for (v in arr) println(v) }
    fun c(r: IntRange) { for (v in r) println(v) }
    fun d(list: ArrayList<Int>) { for (v in list) println(v) }
    fun e(m: HashMap<String, Int>) { for (v in m.values) println(v) }
    fun f(list: ArrayList<Long>) { for (v in list) println(v) }
    fun g(list: ArrayList<Double>) { for (v in list) println(v) }
    fun h(list: ArrayList<Int>) { for (v in list) print(v) }
    fun i(list: List<Int>) { for (v in list) print(v) }
    fun j(list: ArrayList<Int>) { for (v in list) { println(v); println(v) } }
    fun k(list: ArrayList<Int>) { for (v in list) println(v + 1) }
}

fun main() {
    val list = ArrayList<Int>()
    list.add(1)
    Q().d(list)
    println(list.size)
}
