interface Ev
data class Meta(val event: Ev, val tag: String) : Ev
class Plain(val name: String) : Ev

fun Ev.tagged(tag: String): Ev = when (this) {
    is Meta -> Meta(event, tag)
    else -> Meta(this, tag)
}

fun Ev.tagged2(tag: String): Ev = when {
    this is Meta -> Meta(event, tag)
    else -> Meta(this, tag)
}

val Meta.event: Ev get() = event

fun main() {
    println(Plain("a").tagged("x"))
    println(Plain("b").tagged2("y"))
}
