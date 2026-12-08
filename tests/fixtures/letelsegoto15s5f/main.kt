fun <OUT> render(): (OUT?, String) -> String = { out: OUT?, t -> out?.let { t } ?: "" }

fun foo(s: String): String = s + "!"

fun a1(o: String?, t: String): String = o?.let { t } ?: ""
fun a3(o: String?, t: String): String = o?.let { foo(t) } ?: ""
fun a7(o: String?, t: String): String = o?.let { val x = t; x } ?: ""
fun a8(o: String?): String = o?.let { it } ?: ""
fun a9(o: String?, t: String): String = o?.run { t } ?: ""

fun main() {
    val f = render<String>()
    println(f("a", "yes"))
    println(f(null, "no"))
    println(a1("a", "b") + a3(null, "c") + a7("d", "e") + a8("f") + a9(null, "g"))
}
