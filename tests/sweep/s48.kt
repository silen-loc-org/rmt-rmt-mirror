fun main() { val s = StringBuilder().apply { append("a"); append(1) }.toString(); println(s); val n = "x".let { it.length + 1 }; println(n); println(with("abc") { length }) }
