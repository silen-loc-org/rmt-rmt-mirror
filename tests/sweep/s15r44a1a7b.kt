import kotlin.reflect.KProperty

class G {
    operator fun <T> getValue(thisRef: Any?, p: KProperty<*>): T = 5 as T
    operator fun <T> setValue(thisRef: Any?, p: KProperty<*>, v: T) { println("set " + v) }
}

class Holder {
    val n: Int by G()
    var m: Int by G()
}

fun main() {
    val h = Holder()
    println(h.n)
    h.m = 4
    println(h.m)
    val local: Int by G()
    println(local)
}
