import kotlin.properties.Delegates

class Holder {
    val m: Int by Delegates.observable(1) { prop, old, new ->
        println("${prop.name}: $old -> $new")
    }
    val nn: String? by Delegates.observable(null) { _, _, new -> println("nn $new") }
    val v: Int by Delegates.vetoable(1) { _, old, new -> new > old }
    private val p: Int by Delegates.observable(3) { _, old, new -> println("p $old $new") }

    fun use(): Int {
        return m + v + p
    }
}

object Singleton {
    val s: Int by Delegates.observable(5) { _, old, new -> println("s $old $new") }
}

class Outer {
    companion object {
        val c: Int by Delegates.observable(7) { _, old, new -> println("c $old $new") }
    }
}

fun main() {
    val h = Holder()
    println(h.m)
    println(h.nn)
    println(h.v)
    println(h.use())
    println(Singleton.s)
    println(Outer.c)
}
