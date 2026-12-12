import kotlin.properties.Delegates
import kotlin.reflect.KProperty

class Bounded(var v: Int) {
    operator fun getValue(thisRef: Any?, p: KProperty<*>): Int = v
    operator fun setValue(thisRef: Any?, p: KProperty<*>, x: Int) {
        v = x
    }
}

class Acc {
    var limit: Int by Bounded(10)
    var total: Long by Delegates.observable(1L) { _, o, n -> println("total $o -> $n") }
}

fun main() {
    val acc = Acc()
    acc.limit = 20
    acc.limit += 3
    acc.limit++
    println(acc.limit)
    acc.total = 1000
    println(acc.total)
    println(acc.limit)
}
