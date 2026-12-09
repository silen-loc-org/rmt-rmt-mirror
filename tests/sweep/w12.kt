fun main() { println(String.format("%05d|%.2f|%s", 42, 3.14159, "x")); println("%x".format(255)); println("a,b,,c".split(",").filter { it.isNotEmpty() }) }
