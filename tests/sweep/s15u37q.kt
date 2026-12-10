class Box(val s: String) {
    val prop: String get() = s
    fun get(): String = s
}

fun w(): String = "abc"

// A `String` that is a call's result, a concatenation, or a literal is cast to `CharSequence` where the
// `@InlineOnly` `isEmpty()` reads its length; a local or a parameter is not.
fun callResult(): Boolean = w().isEmpty()

fun local(x: String): Boolean = x.isEmpty()

fun localCall(): Boolean {
    val l = w()
    return l.isEmpty()
}

fun memberCall(b: Box): Boolean = b.get().isEmpty()

fun property(b: Box): Boolean = b.prop.isEmpty()

fun concat(x: String): Boolean = (x + "y").isEmpty()

fun notEmpty(): Boolean = w().isNotEmpty()

fun block(): Boolean {
    return w().isEmpty()
}

fun cond(): Boolean = if (w().isEmpty()) true else false

fun literal(): Boolean = "lit".isEmpty()

fun listElement(x: List<String>): Boolean = x[0].isEmpty()

// A `Boolean` `isEmpty()` of a call's result that is printed: its expansion's entry goes (derived from kotlinc output).
fun printed() {
    println(w().isEmpty())
}


fun main() {
    println(callResult())
    println(local("x"))
    println(localCall())
    println(memberCall(Box("")))
    println(property(Box("")))
    println(concat(""))
    println(notEmpty())
    println(block())
    println(cond())
    println(literal())
    println(listElement(listOf("")))
    printed()
}
