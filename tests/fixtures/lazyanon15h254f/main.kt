class Tag(private val text: String) {
    operator fun getValue(thisRef: Any?, property: kotlin.reflect.KProperty<*>): String = text + ":" + property.name
}

class Doubler(private val factor: Int) {
    operator fun getValue(thisRef: Any?, property: kotlin.reflect.KProperty<*>): Int = factor * 2
}

class Host(val n: Int) {
    fun make(): Any = object {
        val d: Int by Doubler(n)
        fun show(): Int = d + 1
    }
}

fun main() {
    val o = object { val v: Int by lazy { 41 } }
    println(o.v + 1)

    val base = 5
    val p = object {
        val v: Int by lazy { base * 2 }
        val s: String by lazy { "s" + base }
        fun show(): String = "$v $s"
    }
    println(p.show())
    println(p.s.length)

    val q = object {
        val label: String by Tag("x")
        private val hidden: Int by lazy { 7 }
        fun hid(): Int = hidden
    }
    println(q.label)
    println(q.hid())

    val k = 3
    val r = object {
        val a: Int by Doubler(k)
        val b: String by lazy { "b$k" }
        fun all(): String = "$a $b"
    }
    println(r.all())
    println(Host(4).make().toString().isNotEmpty())
}
