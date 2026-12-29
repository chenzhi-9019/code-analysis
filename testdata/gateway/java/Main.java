import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.io.IOException;

public class Main {
    public static void main(String[] args) throws IOException {
        BufferedReader input = new BufferedReader(new InputStreamReader(System.in));
        String line;
        while ((line = input.readLine()) != null) {
            String[] row = line.split(" +");
            Session session = new Session(row[1], row[0].charAt(0));
            StringBuilder results = new StringBuilder();
            for (int i = 2; i < row.length; i++) {
                results.append(session.apply(row[i]));
            }
            System.out.println(results);
        }
    }
}
