// A delegated property incremented and assigned inside and outside its class (row 15r44a1a, shape 4).
import kotlin.reflect.KProperty

class Counter {
    var hits = 0
    operator fun getValue(thisRef: Any?, property: KProperty<*>): Int = hits
    operator fun setValue(thisRef: Any?, property: KProperty<*>, newValue: Int) {
        hits = newValue
    }
}

class Holder {
    var n: Int by Counter()
    fun set5() {
        n = 5
    }
    fun add3() {
        n += 3
    }
    fun inc(): Int {
        n++
        return n
    }
    fun postInc() {
        n--
    }
}

fun main() {
    val h = Holder()
    h.set5()
    h.add3()
    println(h.inc())
    h.postInc()
    h.n++
    h.n += 2
    println(h.n)
    val r = h.n++
    println(r)
}
