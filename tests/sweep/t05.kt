fun join(vararg parts: String, sep: String = ",") = parts.joinToString(sep)
fun main() { val xs = arrayOf("a", "b"); println(join(*xs, "c")); println(join("x", sep = "-")) }
