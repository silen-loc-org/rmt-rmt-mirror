class Stamp(private val prefix: String) {
    operator fun getValue(thisRef: Any?, property: kotlin.reflect.KProperty<*>): String = prefix + "/" + property.name
}

class Scale(private val factor: Int) {
    operator fun getValue(thisRef: Any?, property: kotlin.reflect.KProperty<*>): Int = factor * 3
}

class Account(val id: Int) {
    fun report(): Any = object {
        val code: Int by Scale(id)
        val tag: String by lazy { "acct" }
        fun line(): String = "$code $tag"
    }
}

fun main() {
    val lazyOnly = object { val v: Int by lazy { 41 } }
    println(lazyOnly.v + 1)

    val base = 5
    val two = object {
        val v: Int by lazy { base * 2 }
        val s: String by lazy { "s" + v + base }
        fun show(): String = "$v $s"
    }
    println(two.show())
    println(two.s.length)

    val tagged = object {
        val label: String by Stamp("x")
        private val hidden: Int by lazy { 7 }
        fun hid(): Int = hidden
    }
    println(tagged.label)
    println(tagged.hid())

    val counter = object {
        var reads = 0
        val value: Int by lazy { reads++; 41 + reads }
    }
    println(counter.value + counter.value)
    println("reads=${counter.reads}")

    println(Account(7).report().toString().isNotEmpty())
    val k = 3
    val mixed = object {
        val a: Int by Scale(k)
        val b: String by lazy { "b$k" }
        fun all(): String = "$a $b"
    }
    println(mixed.all())
}
